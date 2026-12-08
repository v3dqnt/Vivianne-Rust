//! What a thread's message box was set to, kept between launches: the text typed and not sent, the thinking level, the
//! approval mode and the model. One small file per thread under `~/.viv/agent/composer/<thread>.json`, so writing one
//! thread never rewrites another's and a damaged file costs one thread's box and nothing else.
//!
//! Reading never fails and never trusts: a file that is missing, damaged, too big, from a newer build or about a thread
//! id that could not be a file name is the same as no file, and a field that is out of range is dropped on its own.
//! Writing is atomic. Nothing is written for a thread whose box is as it started, and the file is removed once it is.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use vivianne_core::{Mode, Thinking};

/// Format of the file. A newer one is left alone, read by nothing and rewritten by nothing.
const VERSION: u32 = 1;
/// Longest draft kept, in characters; a longer one is cut, not refused. A pasted file should not fill the disk.
pub const MAX_DRAFT: usize = 100_000;
/// Biggest file read at all.
const MAX_FILE: u64 = 512 * 1024;
/// How long an unsent draft is offered back to a new thread, and how long any file is kept.
const OFFER_DAYS: u64 = 30;
const KEEP_DAYS: u64 = 60;
const DAY: u64 = 86_400;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Composer {
    #[serde(default)]
    pub version: u32,
    /// Typed and not sent.
    #[serde(default)]
    pub draft: String,
    #[serde(default)]
    pub thinking: Option<Thinking>,
    #[serde(default)]
    pub mode: Option<Mode>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    /// The folder the thread works in, so a draft is offered back only there.
    #[serde(default)]
    pub workspace: Option<String>,
    /// Seconds since 1970.
    #[serde(default)]
    pub updated_at: u64,
}

fn dir() -> PathBuf {
    vivianne_ai::paths::viv_home_path(&["agent", "composer"])
}

/// A thread id is a file name here, so only plain ones are taken.
fn safe(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn file(id: &str) -> Option<PathBuf> {
    safe(id).then(|| dir().join(format!("{id}.json")))
}

fn clean_word(word: Option<String>) -> Option<String> {
    word.map(|w| w.trim().to_owned())
        .filter(|w| !w.is_empty() && w.len() <= 200 && !w.contains(char::is_control))
}

impl Composer {
    /// The box as it should be read back: the draft capped and free of NUL, every other field in range.
    #[must_use]
    pub fn tidy(mut self) -> Self {
        self.draft = self
            .draft
            .chars()
            .filter(|c| *c != '\0')
            .take(MAX_DRAFT)
            .collect();
        self.provider = clean_word(self.provider);
        self.model = clean_word(self.model);
        // A model is a pair: half of one is none.
        if self.provider.is_none() || self.model.is_none() {
            self.provider = None;
            self.model = None;
        }
        self.workspace = clean_word(self.workspace);
        self.version = VERSION;
        self
    }

    /// Whether there is anything worth a file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.draft.is_empty()
            && self.thinking.is_none()
            && self.mode.is_none()
            && self.provider.is_none()
    }
}

/// Reads the file at `path`, however damaged: `None` for no usable file.
fn read_at(path: &std::path::Path) -> Option<Composer> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    // Field by field, so one that is out of range (an unknown mode) does not take the draft with it.
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let version = value.get("version").and_then(serde_json::Value::as_u64)?;
    if version > u64::from(VERSION) || version == 0 {
        return None;
    }
    let pick = |key: &str| value.get(key).cloned();
    let text_of = |key: &str| pick(key).and_then(|v| v.as_str().map(str::to_owned));
    Some(
        Composer {
            version: VERSION,
            draft: text_of("draft").unwrap_or_default(),
            thinking: pick("thinking").and_then(|v| serde_json::from_value(v).ok()),
            mode: pick("mode").and_then(|v| serde_json::from_value(v).ok()),
            provider: text_of("provider"),
            model: text_of("model"),
            workspace: text_of("workspace"),
            updated_at: value
                .get("updated_at")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0),
        }
        .tidy(),
    )
}

/// What `thread`'s box was left as, if anything.
#[must_use]
pub fn load(thread: &str) -> Option<Composer> {
    read_at(&file(thread)?)
}

fn write_at(path: &std::path::Path, composer: Composer) {
    if composer.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    // Remembering is a nicety: a file that cannot be written costs only the memory. A newer file is left alone.
    if let Ok(text) = std::fs::read_to_string(path)
        && serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v.get("version").and_then(serde_json::Value::as_u64))
            .is_some_and(|v| v > u64::from(VERSION))
    {
        return;
    }
    let _ = vivianne_ai::paths::write_json_atomic(path, &composer.tidy());
}

/// Keeps the box of `thread`; an empty one removes the file.
pub fn save(thread: &str, mut composer: Composer) {
    let Some(path) = file(thread) else { return };
    composer.updated_at = vivianne_runtime::store::now();
    write_at(&path, composer);
}

/// Forgets the box of `thread`, which is gone or sent.
pub fn forget(thread: &str) {
    if let Some(path) = file(thread) {
        let _ = std::fs::remove_file(path);
    }
}

/// The newest unsent draft of a thread in `workspace` that was never saved as a conversation, young enough to be
/// worth offering back: the id to open the next new thread under. A box past its keeping time whose conversation is gone is removed on the way.
#[must_use]
pub fn latest_unsent(workspace: &str, saved: impl Fn(&str) -> bool) -> Option<String> {
    let now = vivianne_runtime::store::now();
    let mut best: Option<(u64, String)> = None;
    for entry in std::fs::read_dir(dir()).ok()?.flatten() {
        let path = entry.path();
        let Some(id) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| path.extension().is_some_and(|e| e == "json") && safe(s))
            .map(str::to_owned)
        else {
            continue;
        };
        let Some(box_) = read_at(&path) else {
            continue;
        };
        // A box whose conversation is gone is removed after a while; one beside a saved conversation is kept with it.
        if now.saturating_sub(box_.updated_at) > KEEP_DAYS * DAY && !saved(&id) {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        let fresh = now.saturating_sub(box_.updated_at) <= OFFER_DAYS * DAY;
        if fresh
            && !box_.draft.trim().is_empty()
            && box_.workspace.as_deref() == Some(workspace)
            && !saved(&id)
            && best.as_ref().is_none_or(|(at, _)| box_.updated_at > *at)
        {
            best = Some((box_.updated_at, id));
        }
    }
    best.map(|(_, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("viv-composer-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    fn typed(draft: &str) -> Composer {
        Composer {
            draft: draft.to_owned(),
            thinking: Some(Thinking::High),
            mode: Some(Mode::Plan),
            provider: Some("openai".into()),
            model: Some("gpt".into()),
            ..Composer::default()
        }
    }

    #[test]
    fn what_was_typed_and_chosen_comes_back() {
        let path = temp("roundtrip");
        write_at(&path, typed("half a thought"));
        let back = read_at(&path).expect("read");
        assert_eq!(back.draft, "half a thought");
        assert_eq!(
            (back.thinking, back.mode),
            (Some(Thinking::High), Some(Mode::Plan))
        );
        assert_eq!(
            (back.provider.as_deref(), back.model.as_deref()),
            (Some("openai"), Some("gpt"))
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_empty_box_leaves_no_file_and_removes_the_old_one() {
        let path = temp("empty");
        write_at(&path, typed("x"));
        assert!(path.exists());
        write_at(&path, Composer::default());
        assert!(!path.exists());
    }

    #[test]
    fn a_damaged_huge_or_newer_file_is_no_file() {
        let path = temp("bad");
        std::fs::write(&path, "{ not json").unwrap();
        assert!(read_at(&path).is_none());
        std::fs::write(&path, r#"{"version":99,"draft":"future"}"#).unwrap();
        assert!(read_at(&path).is_none());
        std::fs::write(&path, r#"{"draft":"no version"}"#).unwrap();
        assert!(read_at(&path).is_none());
        std::fs::write(&path, vec![b'a'; (MAX_FILE + 1) as usize]).unwrap();
        assert!(read_at(&path).is_none());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_newer_file_is_never_overwritten() {
        let path = temp("newer");
        std::fs::write(&path, r#"{"version":99,"draft":"future"}"#).unwrap();
        write_at(&path, typed("mine"));
        assert!(std::fs::read_to_string(&path).unwrap().contains("future"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_field_out_of_range_costs_only_that_field() {
        let path = temp("range");
        std::fs::write(
            &path,
            r#"{"version":1,"draft":"keep me","mode":"god","thinking":"max","provider":"p"}"#,
        )
        .unwrap();
        let back = read_at(&path).expect("read");
        assert_eq!(back.draft, "keep me");
        assert!(back.mode.is_none() && back.thinking.is_none());
        assert!(
            back.provider.is_none() && back.model.is_none(),
            "half a model is none"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_huge_draft_is_cut_and_nul_is_dropped() {
        let long = format!("a\0{}", "b".repeat(MAX_DRAFT + 50));
        let tidy = typed(&long).tidy();
        assert_eq!(tidy.draft.chars().count(), MAX_DRAFT);
        assert!(!tidy.draft.contains('\0'));
    }

    #[test]
    fn only_plain_thread_ids_are_file_names() {
        assert!(safe("3f2a9c1e-0b7d-4c55-9a10-aaaaaaaaaaaa"));
        for bad in ["", "../x", "a/b", "a\\b", "a.json", &"x".repeat(81)] {
            assert!(!safe(bad), "{bad}");
        }
        assert!(file("../escape").is_none());
    }
}
