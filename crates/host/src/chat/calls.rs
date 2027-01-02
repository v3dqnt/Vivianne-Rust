//! Live voice calls kept with the thread they were made in: what was said, the tasks the voice handed to the coding
//! agent, and the recording as an MP3. They live beside the thread, not in it, under
//! `~/.viv/agent/media/calls/<thread>/` (the one place the chat may open media from), so a thread saved before calls
//! existed reads exactly as it did (R3.5). Each call is one `<id>.json` and its `<id>.mp3`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::items::Item;

/// What one call may keep (R3.7): lines said and tasks handed over, and the longest line or result.
const MAX_LINES: usize = 2_000;
const MAX_TASKS: usize = 200;
const MAX_TEXT: usize = 8_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// `you` or `vivianne`.
    pub who: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    /// The tool the voice used: `ask_vivianne`, `set_model`, ...
    pub name: String,
    /// What it was asked, in a line.
    pub summary: String,
    /// What came of it, once it did.
    #[serde(default)]
    pub result: Option<String>,
}

/// A finished call, as the interface hands it over and as it is saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub id: String,
    /// When it began, as `YYYY-MM-DD HH:MM` in UTC.
    pub at: String,
    pub seconds: f32,
    /// How many of the person's messages came before it, so it is put back where it happened.
    #[serde(default)]
    pub after_users: usize,
    #[serde(default)]
    pub lines: Vec<Line>,
    #[serde(default)]
    pub tasks: Vec<Task>,
    /// The recording's file name, saved; the full path when shown.
    #[serde(default)]
    pub audio: Option<String>,
}

/// A thread id or call id is a plain name, never a path.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn root() -> PathBuf {
    vivianne_ai::paths::viv_home_path(&["agent", "media", "calls"])
}

/// Where a recording waits until the interface says which thread it belongs to.
#[must_use]
pub fn inbox_file(id: &str) -> Option<PathBuf> {
    plain(id).then(|| root().join("inbox").join(format!("{id}.mp3")))
}

fn folder(thread: &str) -> Option<PathBuf> {
    (plain(thread) && thread != "inbox").then(|| root().join(thread))
}

fn trimmed(mut call: Call) -> Call {
    call.lines.truncate(MAX_LINES);
    call.tasks.truncate(MAX_TASKS);
    for line in &mut call.lines {
        line.text = clip(&line.text);
    }
    for task in &mut call.tasks {
        task.summary = clip(&task.summary);
        task.result = task.result.take().map(|r| clip(&r));
    }
    call
}

fn clip(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}

/// Keeps a call with its thread: moves its recording out of the inbox and writes its record. Returns the call as it
/// is shown, with the recording's full path.
///
/// # Errors
/// The ids are not plain names, or the files could not be written.
pub fn save(thread: &str, call: Call) -> Result<Call, String> {
    save_in(&root(), thread, call)
}

fn save_in(root: &Path, thread: &str, call: Call) -> Result<Call, String> {
    if !plain(thread) || thread == "inbox" || !plain(&call.id) {
        return Err("That call cannot be kept.".to_owned());
    }
    let mut call = trimmed(call);
    let dir = root.join(thread);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // The interface names the recording; only one that is in the inbox is taken.
    let waiting = root.join("inbox").join(format!("{}.mp3", call.id));
    let name = format!("{}.mp3", call.id);
    call.audio = if waiting.is_file() {
        let kept = dir.join(&name);
        std::fs::rename(&waiting, &kept)
            .or_else(|_| std::fs::copy(&waiting, &kept).map(drop))
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&waiting);
        Some(name)
    } else {
        None
    };
    vivianne_ai::paths::write_json_atomic(&dir.join(format!("{}.json", call.id)), &call)?;
    Ok(shown(&dir, call))
}

fn shown(dir: &Path, mut call: Call) -> Call {
    call.audio = call
        .audio
        .filter(|name| plain(name.trim_end_matches(".mp3")))
        .map(|name| dir.join(name).display().to_string())
        .filter(|path| Path::new(path).is_file());
    call
}

/// The calls kept with a thread, oldest first. One that cannot be read is left out.
#[must_use]
pub fn load(thread: &str) -> Vec<Call> {
    folder(thread).map_or_else(Vec::new, |dir| load_in(&dir))
}

fn load_in(dir: &Path) -> Vec<Call> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut calls: Vec<Call> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .filter_map(|text| serde_json::from_str::<Call>(&text).ok())
        .filter(|call| plain(&call.id))
        .map(|call| shown(dir, trimmed(call)))
        .collect();
    calls.sort_by(|a, b| a.id.cmp(&b.id));
    calls
}

/// Puts each call back where it happened: after the `after_users`-th message of the person and what answered it.
pub fn merge(items: &mut Vec<Item>, calls: Vec<Call>) {
    for call in calls {
        let mut users = 0;
        let at = items
            .iter()
            .position(|item| {
                if matches!(item, Item::User(_)) {
                    if users == call.after_users {
                        return true;
                    }
                    users += 1;
                }
                false
            })
            .unwrap_or(items.len());
        items.insert(at, Item::Call(call));
    }
}

/// After a rewind: sets aside the calls made after the messages that are gone, so they do not come back at the end of
/// the thread when it is opened again. They are moved into `rewound/`, not deleted.
pub fn set_aside(thread: &str, kept_users: usize) {
    if let Some(dir) = folder(thread) {
        set_aside_in(&dir, kept_users);
    }
}

fn set_aside_in(dir: &Path, kept_users: usize) {
    let away = dir.join("rewound");
    for call in load_in(dir)
        .into_iter()
        .filter(|c| c.after_users > kept_users)
    {
        if std::fs::create_dir_all(&away).is_err() {
            return;
        }
        for ext in ["json", "mp3"] {
            let name = format!("{}.{ext}", call.id);
            let _ = std::fs::rename(dir.join(&name), away.join(&name));
        }
    }
}

/// Removes everything kept for a thread that is gone. Best effort.
pub fn remove(thread: &str) {
    if let Some(dir) = folder(thread) {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(id: &str, after_users: usize) -> Call {
        Call {
            id: id.to_owned(),
            at: "2026-12-18 10:00".to_owned(),
            seconds: 12.0,
            after_users,
            lines: vec![Line {
                who: "you".into(),
                text: "hello".into(),
            }],
            tasks: vec![Task {
                name: "ask_vivianne".into(),
                summary: "list files".into(),
                result: None,
            }],
            audio: None,
        }
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("viv-calls-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn a_saved_call_comes_back_with_its_recording_moved_in() {
        let root = temp("save");
        std::fs::create_dir_all(root.join("inbox")).unwrap();
        std::fs::write(root.join("inbox").join("c1.mp3"), b"mp3").unwrap();
        let shown = save_in(&root, "t1", call("c1", 1)).unwrap();
        assert!(
            shown
                .audio
                .as_deref()
                .is_some_and(|p| p.ends_with("c1.mp3"))
        );
        assert!(
            !root.join("inbox").join("c1.mp3").exists(),
            "taken out of the inbox"
        );
        let loaded = load_in(&root.join("t1"));
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].lines[0].text, "hello");
        assert!(loaded[0].audio.is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_call_without_a_recording_is_still_kept() {
        let root = temp("quiet");
        let shown = save_in(&root, "t1", call("c2", 0)).unwrap();
        assert_eq!(shown.audio, None);
        assert_eq!(load_in(&root.join("t1")).len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn names_that_are_paths_are_refused() {
        let root = temp("names");
        assert!(save_in(&root, "../x", call("c3", 0)).is_err());
        assert!(save_in(&root, "t1", call("../c", 0)).is_err());
        assert!(save_in(&root, "inbox", call("c4", 0)).is_err());
        assert!(inbox_file("a/b").is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_call_is_put_back_after_the_message_it_followed() {
        let mut items = vec![
            Item::User("one".into()),
            Item::Assistant("a".into()),
            Item::User("two".into()),
            Item::Assistant("b".into()),
        ];
        merge(
            &mut items,
            vec![call("c1", 1), call("c2", 2), call("c3", 0)],
        );
        let kinds: Vec<&str> = items
            .iter()
            .map(|i| match i {
                Item::Call(c) => c.id.as_str(),
                Item::User(_) => "user",
                _ => "reply",
            })
            .collect();
        assert_eq!(kinds, ["c3", "user", "reply", "c1", "user", "reply", "c2"]);
    }

    #[test]
    fn a_rewind_sets_aside_the_calls_after_the_messages_that_went() {
        let root = temp("aside");
        let dir = root.join("t1");
        for (id, after) in [("c1", 1), ("c2", 3)] {
            save_in(&root, "t1", call(id, after)).unwrap();
        }
        set_aside_in(&dir, 2);
        assert!(
            dir.join("rewound").join("c2.json").is_file(),
            "moved, not deleted"
        );
        let left: Vec<String> = load_in(&dir).into_iter().map(|c| c.id).collect();
        assert_eq!(left, ["c1"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_is_too_long_is_cut() {
        let mut long = call("c5", 0);
        long.lines = vec![
            Line {
                who: "you".into(),
                text: "x".repeat(MAX_TEXT + 50)
            };
            MAX_LINES + 5
        ];
        let long = trimmed(long);
        assert_eq!(long.lines.len(), MAX_LINES);
        assert_eq!(long.lines[0].text.len(), MAX_TEXT);
    }
}
