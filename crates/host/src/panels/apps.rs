//! What micro-apps show the person: the text panels they keep in `<home>/apps/panels/` (see `docs/micro-apps`).
//! Read as plain files, so the page needs no connection to the app API.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppPanel {
    pub app: String,
    pub title: String,
    pub text: String,
    /// A board as columns of cards, when the app sent one.
    #[serde(default)]
    pub columns: serde_json::Value,
}

/// Every app's panel of this machine's state folder.
pub fn current() -> Result<Vec<AppPanel>, String> {
    Ok(panels(&vivianne_ai::paths::viv_home()?))
}

/// Every app's panel, by app id.
#[must_use]
pub fn panels(home: &std::path::Path) -> Vec<AppPanel> {
    let mut all: Vec<AppPanel> = std::fs::read_dir(home.join("apps").join("panels"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|t| serde_json::from_str(&t).ok())
        .collect();
    all.sort_by(|a, b| a.app.cmp(&b.app));
    all
}

/// Every app the person has met, for the Apps page's home.
pub fn list() -> Result<Vec<vivianne_remote::apps_list::AppInfo>, String> {
    vivianne_remote::apps_list::listing(&vivianne_ai::paths::viv_home()?)
}

/// Records that the person pressed button `action` on card `card` of `app`'s panel; the app collects it with
/// `panel.actions`. Only an app that has a panel can be pressed.
pub fn press(app: &str, card: &str, action: &str) -> Result<(), String> {
    use std::io::Write as _;
    let home = vivianne_ai::paths::viv_home()?;
    if !app
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        || !panels(&home).iter().any(|p| p.app == app)
    {
        return Err("that app has no panel".to_owned());
    }
    let dir = home.join("apps").join("panel-actions");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{app}.jsonl"));
    if std::fs::read_to_string(&path).map_or(0, |t| t.lines().count()) >= 100 {
        return Err("the app has not collected its earlier presses".to_owned());
    }
    let line = serde_json::json!({ "card": card.chars().take(40).collect::<String>(), "action": action.chars().take(30).collect::<String>() });
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    writeln!(f, "{line}").map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn panels_are_read_in_app_order_and_a_broken_file_is_skipped() {
        let h = std::env::temp_dir().join(format!("viv-hostpanels-{}", std::process::id()));
        let dir = h.join("apps").join("panels");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("b.json"),
            r#"{"app":"b","title":"B","text":"two"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("a.json"),
            r#"{"app":"a","title":"A","text":"one"}"#,
        )
        .unwrap();
        std::fs::write(dir.join("c.json"), "not json").unwrap();
        let got = super::panels(&h);
        assert_eq!(
            got.iter().map(|p| p.app.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        let _ = std::fs::remove_dir_all(&h);
    }
}
