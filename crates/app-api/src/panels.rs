//! Panels: a titled block of plain text an app keeps up to date for the person (`panel.set`), shown by the desktop
//! app and by `viv apps panels`. One panel per app, kept in `<home>/apps/panels/<app>.json`. It is text only (never
//! markup the app could use to run anything), cut to [`MAX_TEXT`], and removed when the app is revoked or `panel.clear`
//! is called.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const MAX_TITLE: usize = 80;
pub const MAX_TEXT: usize = 20_000;

/// At most this many columns, cards in a column, and buttons on a card.
pub const MAX_COLUMNS: usize = 8;
pub const MAX_CARDS: usize = 100;
pub const MAX_ACTIONS: usize = 4;
/// Queued presses the app has not collected yet.
pub const MAX_QUEUED: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Card {
    pub id: String,
    pub title: String,
    /// Buttons on the card; pressing one is queued for the app (`panel.actions`).
    #[serde(default)]
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Column {
    pub title: String,
    #[serde(default)]
    pub cards: Vec<Card>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Panel {
    pub app: String,
    pub title: String,
    pub text: String,
    /// A board drawn as columns of cards, when the app sends one; `text` is then the plain fallback.
    #[serde(default)]
    pub columns: Vec<Column>,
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

pub fn set(
    home: &Path,
    app: &str,
    title: &str,
    text: &str,
    columns: Vec<Column>,
) -> Result<(), String> {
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
        columns: tidy(columns),
    };
    let path = file(home, app);
    std::fs::create_dir_all(path.parent().unwrap_or(home)).map_err(|e| e.to_string())?;
    std::fs::write(
        &path,
        serde_json::to_string(&panel).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

/// Columns, cards and buttons cut to their limits, and every string made plain.
fn tidy(columns: Vec<Column>) -> Vec<Column> {
    let line = |t: &str, n: usize| plain(t, n).replace(['\n', '\t'], " ");
    columns
        .into_iter()
        .take(MAX_COLUMNS)
        .map(|c| Column {
            title: line(&c.title, 40),
            cards: c
                .cards
                .into_iter()
                .take(MAX_CARDS)
                .map(|k| Card {
                    id: line(&k.id, 40),
                    title: line(&k.title, 200),
                    actions: k
                        .actions
                        .into_iter()
                        .take(MAX_ACTIONS)
                        .map(|a| line(&a, 30))
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

fn actions_file(home: &Path, app: &str) -> PathBuf {
    home.join("apps")
        .join("panel-actions")
        .join(format!("{app}.jsonl"))
}

/// Queues a press of `action` on card `card` for `app` to collect. Refused for an app with no panel, and past
/// [`MAX_QUEUED`]. The person's own press only: nothing an app sends reaches here.
pub fn press(home: &Path, app: &str, card: &str, action: &str) -> Result<(), String> {
    use std::io::Write as _;
    if !valid(app) || !list(home).iter().any(|p| p.app == app) {
        return Err("that app has no panel".to_owned());
    }
    let path = actions_file(home, app);
    let queued = std::fs::read_to_string(&path).map_or(0, |t| t.lines().count());
    if queued >= MAX_QUEUED {
        return Err("the app has not collected its earlier presses".to_owned());
    }
    std::fs::create_dir_all(path.parent().unwrap_or(home)).map_err(|e| e.to_string())?;
    let line =
        serde_json::json!({ "card": plain(card, 40), "action": plain(action, 30) }).to_string();
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    writeln!(f, "{line}").map_err(|e| e.to_string())
}

/// What was pressed since the app last asked (each is `{card, action}`), oldest first; the queue is emptied.
#[must_use]
pub fn take_presses(home: &Path, app: &str) -> Vec<serde_json::Value> {
    if !valid(app) {
        return Vec::new();
    }
    let path = actions_file(home, app);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let _ = std::fs::remove_file(&path);
    text.lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

pub fn clear(home: &Path, app: &str) {
    if valid(app) {
        let _ = std::fs::remove_file(file(home, app));
        let _ = std::fs::remove_file(actions_file(home, app));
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
        set(&h, "kit", "Build\n status", "ok\x1b[2J\nline", Vec::new()).unwrap();
        set(&h, "kit", "Build", &"x".repeat(MAX_TEXT + 50), Vec::new()).unwrap();
        let all = list(&h);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].text.len(), MAX_TEXT);
        set(&h, "kit", "T", "a\x1b[2Jb", Vec::new()).unwrap();
        assert_eq!(list(&h)[0].text, "a[2Jb");
        assert!(set(&h, "../x", "T", "t", Vec::new()).is_err());
        assert!(set(&h, "kit", "  ", "t", Vec::new()).is_err());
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
        Vec::new(),
    )
    .unwrap();
    let p = &list(&h)[0];
    assert_eq!((p.title.as_str(), p.text.as_str()), ("okdevorppa", "xy"));
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn a_board_is_cut_to_its_limits_and_a_press_is_queued_once_for_the_app() {
    let h = std::env::temp_dir().join(format!("viv-board-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&h);
    let card = |i: usize| Card {
        id: i.to_string(),
        title: "t".repeat(500),
        actions: (0..9).map(|n| format!("a{n}")).collect(),
    };
    let col = |n: &str| Column {
        title: n.into(),
        cards: (0..150).map(card).collect(),
    };
    let cols: Vec<Column> = (0..12).map(|i| col(&format!("c{i}"))).collect();
    set(&h, "kit", "Board", "", cols).unwrap();
    let p = &list(&h)[0];
    assert_eq!(p.columns.len(), MAX_COLUMNS);
    assert_eq!(p.columns[0].cards.len(), MAX_CARDS);
    assert_eq!(p.columns[0].cards[0].title.chars().count(), 200);
    assert_eq!(p.columns[0].cards[0].actions.len(), MAX_ACTIONS);
    assert!(press(&h, "nobody", "1", "a0").is_err());
    press(&h, "kit", "1", "a0").unwrap();
    press(&h, "kit", "2", "a1").unwrap();
    let got = take_presses(&h, "kit");
    assert_eq!(got.len(), 2);
    assert_eq!(got[0]["card"], "1");
    assert!(take_presses(&h, "kit").is_empty());
    let _ = std::fs::remove_dir_all(&h);
}
