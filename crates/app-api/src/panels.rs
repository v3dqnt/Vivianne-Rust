//! Panels: a titled block of plain text an app keeps up to date for the person (`panel.set`), shown by the desktop
//! app and by `viv apps panels`. One panel per app, kept in `<home>/apps/panels/<app>.json`. It is text only (never
//! markup the app could use to run anything), cut to [`MAX_TEXT`], and removed when the app is revoked or `panel.clear`
//! is called.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const MAX_TITLE: usize = 80;
pub const MAX_TEXT: usize = 20_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Panel {
    pub app: String,
    pub title: String,
    pub text: String,
}

fn file(home: &Path, app: &str) -> PathBuf {
    home.join("apps").join("panels").join(format!("{app}.json"))
}

/// An app id is a file name here, so it must be plain.
fn valid(app: &str) -> bool {
    !app.is_empty()
        && app.len() <= 64
        && app
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Characters that draw nothing or change the direction of text (a title could pose as another app).
fn hidden(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

/// Control characters other than newline and tab are dropped, so a panel cannot move the cursor or hide text.
fn plain(text: &str, max: usize) -> String {
    text.chars()
        .filter(|c| (!c.is_control() && !hidden(*c)) || *c == '\n' || *c == '\t')
        .take(max)
        .collect()
}

pub fn set(home: &Path, app: &str, title: &str, text: &str) -> Result<(), String> {
    if !valid(app) {
        return Err("not a usable app id".to_owned());
    }
    let title = plain(title, MAX_TITLE).replace(['\n', '\t'], " ");
    if title.trim().is_empty() {
        return Err(format!("title: 1 to {MAX_TITLE} characters"));
    }
    let panel = Panel {
        app: app.to_owned(),
        title,
        text: plain(text, MAX_TEXT),
    };
    let path = file(home, app);
    std::fs::create_dir_all(path.parent().unwrap_or(home)).map_err(|e| e.to_string())?;
    std::fs::write(
        &path,
        serde_json::to_string(&panel).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn clear(home: &Path, app: &str) {
    if valid(app) {
        let _ = std::fs::remove_file(file(home, app));
    }
}

#[must_use]
pub fn list(home: &Path) -> Vec<Panel> {
    let mut all: Vec<Panel> = std::fs::read_dir(home.join("apps").join("panels"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|t| serde_json::from_str(&t).ok())
        .collect();
    all.sort_by(|a, b| a.app.cmp(&b.app));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_is_plain_text_one_per_app_and_can_be_cleared() {
        let h = std::env::temp_dir().join(format!("viv-panel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        set(&h, "kit", "Build\n status", "ok\x1b[2J\nline").unwrap();
        set(&h, "kit", "Build", &"x".repeat(MAX_TEXT + 50)).unwrap();
        let all = list(&h);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].text.len(), MAX_TEXT);
        set(&h, "kit", "T", "a\x1b[2Jb").unwrap();
        assert_eq!(list(&h)[0].text, "a[2Jb");
        assert!(set(&h, "../x", "T", "t").is_err());
        assert!(set(&h, "kit", "  ", "t").is_err());
        clear(&h, "kit");
        assert!(list(&h).is_empty());
        let _ = std::fs::remove_dir_all(&h);
    }
}

#[test]
fn a_title_cannot_hide_or_flip_text() {
    let h = std::env::temp_dir().join(format!("viv-panel-bidi-{}", std::process::id()));
    set(
        &h,
        "kit",
        "ok\u{202E}devorppa\u{200B}",
        "x\u{2028}y\u{FEFF}",
    )
    .unwrap();
    let p = &list(&h)[0];
    assert_eq!((p.title.as_str(), p.text.as_str()), ("okdevorppa", "xy"));
    let _ = std::fs::remove_dir_all(&h);
}
