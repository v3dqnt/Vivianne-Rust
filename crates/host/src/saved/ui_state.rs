//! What the window remembers between launches: the model last used and each workspace's banner. A small file,
//! `~/.viv/agent/viv-ui-state.json`; a missing or unreadable one is the same as an empty one.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// What one thread was set to in the composer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadControls {
    /// The file access mode, as `settings.json` spells it.
    #[serde(default)]
    pub sandbox: Option<String>,
    /// Agent teamwork.
    #[serde(default)]
    pub team: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// `(provider, model)` of the last model picked for a thread.
    #[serde(default)]
    pub model: Option<(String, String)>,
    /// Written by builds that had a side panel; kept so they find it again.
    #[serde(default)]
    pub rail_tab: Option<String>,
    /// As `rail_tab`.
    #[serde(default)]
    pub rail_collapsed: Vec<String>,
    /// By thread id. ponytail: entries of deleted threads stay; prune them if this file ever grows big.
    #[serde(default)]
    pub threads: BTreeMap<String, ThreadControls>,
    /// The picture at the top of the sidebar, by workspace folder.
    #[serde(default)]
    pub banners: BTreeMap<String, String>,
    /// How diffs are shown.
    #[serde(default)]
    pub diff: crate::saved::diff_prefs::DiffPrefs,
    /// Whether other coding agents' sessions are brought in on their own. Unset means yes.
    #[serde(default)]
    pub import_sessions: Option<bool>,
    /// Whether the first-run walk-through was finished or skipped. Unset: it was, if this install has been used.
    #[serde(default)]
    pub onboarded: Option<bool>,
    /// Settings, Appearance.
    #[serde(default, deserialize_with = "crate::saved::appearance::lenient")]
    pub appearance: crate::saved::appearance::Appearance,
}

fn file() -> std::path::PathBuf {
    vivianne_ai::paths::viv_home_path(&["agent", "viv-ui-state.json"])
}

#[must_use]
pub fn read_at(path: &std::path::Path) -> State {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

#[must_use]
pub fn load() -> State {
    read_at(&file())
}

fn update_at(path: &std::path::Path, change: impl FnOnce(&mut State)) {
    let mut state = match vivianne_runtime::damaged::read_to_change(path) {
        Ok(state) => state,
        Err(why) => {
            vivianne_core::debuglog::log("app", why);
            return;
        }
    };
    change(&mut state);
    // Remembering is a nicety: a file that cannot be written costs only the memory.
    let _ = vivianne_ai::paths::write_json_atomic(path, &state);
}

/// What `thread` was set to, if anything.
#[must_use]
pub fn thread(thread: &str) -> ThreadControls {
    load().threads.remove(thread).unwrap_or_default()
}

pub fn save_thread(thread: &str, controls: ThreadControls) {
    if self::thread(thread) != controls {
        update_at(&file(), |s| {
            s.threads.insert(thread.to_owned(), controls);
        });
    }
}

#[must_use]
pub fn import_sessions() -> bool {
    load().import_sessions.unwrap_or(true)
}

/// Whether the first-run walk-through is over. A file that predates it, with a model picked or threads set, is an
/// install that has been used: it is not walked through.
#[must_use]
pub fn onboarded() -> bool {
    let state = load();
    state
        .onboarded
        .unwrap_or_else(|| state.model.is_some() || !state.threads.is_empty())
}

pub fn save_onboarded(done: bool) {
    update_at(&file(), |s| s.onboarded = Some(done));
}

pub fn save_import_sessions(on: bool) {
    update_at(&file(), |s| s.import_sessions = Some(on));
}

pub fn save_model(provider: &str, model: &str) {
    update_at(&file(), |s| {
        s.model = Some((provider.to_owned(), model.to_owned()))
    });
}

pub fn save_diff(prefs: crate::saved::diff_prefs::DiffPrefs) {
    update_at(&file(), |s| s.diff = prefs);
}

pub fn save_appearance_at(path: &std::path::Path, look: crate::saved::appearance::Appearance) {
    update_at(path, |s| s.appearance = look);
}

pub fn save_appearance(look: crate::saved::appearance::Appearance) {
    save_appearance_at(&file(), look);
}

fn set_banner_at(path: &std::path::Path, workspace: &str, picture: Option<&str>) {
    update_at(path, |s| {
        match picture {
            Some(picture) => s.banners.insert(workspace.to_owned(), picture.to_owned()),
            None => s.banners.remove(workspace),
        };
    });
}

/// Keeps the banner of `workspace`, or with `None` forgets it.
pub fn save_banner(workspace: &str, picture: Option<&str>) {
    set_banner_at(&file(), workspace, picture);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_or_older_file_reads_as_defaults() {
        let path = std::env::temp_dir().join(format!("viv-ui-damaged-{}.json", std::process::id()));
        std::fs::write(&path, "{ not json").expect("writes");
        assert_eq!(read_at(&path), State::default());
        std::fs::write(
            &path,
            r#"{"model":["a","b"],"appearance":{"visuals":"no-such"},"unknown":1}"#,
        )
        .expect("writes");
        let state = read_at(&path);
        assert_eq!(state.model, Some(("a".to_owned(), "b".to_owned())));
        assert_eq!(
            state.appearance,
            crate::saved::appearance::Appearance::default()
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_threads_controls_come_back_and_a_garbled_mode_restricts() {
        use vivianne_tools::confinement::{SandboxMode, mode_from_setting};

        let path = std::env::temp_dir().join(format!("viv-ui-threads-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let set = ThreadControls {
            sandbox: Some("workspace-write".to_owned()),
            team: Some(true),
        };
        update_at(&path, |s| {
            s.threads.insert("t".to_owned(), set.clone());
        });
        update_at(&path, |s| s.rail_tab = Some("files".into()));
        assert_eq!(read_at(&path).threads.get("t"), Some(&set));
        assert_eq!(
            mode_from_setting(Some("wide-open")).0,
            SandboxMode::ReadOnly
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_workspaces_banner_is_remembered_and_forgotten() {
        let path = std::env::temp_dir().join(format!("viv-ui-banner-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        set_banner_at(&path, "/w/alpha", Some("/pictures/a.png"));
        set_banner_at(&path, "/w/beta", Some("/pictures/b.png"));
        set_banner_at(&path, "/w/alpha", None);
        let banners = read_at(&path).banners;
        assert_eq!(banners.get("/w/alpha"), None);
        assert_eq!(
            banners.get("/w/beta").map(String::as_str),
            Some("/pictures/b.png")
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn each_thing_remembered_leaves_the_other_alone_and_a_broken_file_is_empty() {
        let path = std::env::temp_dir().join(format!("viv-ui-state-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        update_at(&path, |s| s.model = Some(("p".into(), "m".into())));
        update_at(&path, |s| s.rail_tab = Some("files".into()));
        assert_eq!(
            read_at(&path),
            State {
                import_sessions: None,
                model: Some(("p".into(), "m".into())),
                rail_tab: Some("files".into()),
                rail_collapsed: Vec::new(),
                threads: BTreeMap::new(),
                banners: BTreeMap::new(),
                diff: crate::saved::diff_prefs::DiffPrefs::default(),
                appearance: crate::saved::appearance::Appearance::default(),
                onboarded: None,
            }
        );
        std::fs::write(&path, "not json").expect("writes");
        assert_eq!(read_at(&path), State::default());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn damaged_settings_are_kept_aside() {
        let dir = std::env::temp_dir().join(format!(
            "viv-damaged_sett-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = dir.join("ui.json");
        std::fs::write(&file, "not json").expect("written");
        update_at(&file, |s| s.onboarded = Some(true));
        let mut aside = file.into_os_string();
        aside.push(".damaged");
        assert_eq!(std::fs::read(aside).expect("kept"), b"not json");
        let _ = std::fs::remove_dir_all(dir);
    }
}
