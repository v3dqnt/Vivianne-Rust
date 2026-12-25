//! The apps the person has met, as a page lists them: who they are, what they may do and what they spent today. Read
//! from `~/.viv/apps/grants.json`; the desktop app reaches it through the host.

use std::path::Path;

use serde::Serialize;
use vivianne_app_api::Capability;
use vivianne_app_api::grants::{DEFAULT_DAILY_TOKENS, Grants, today};
use vivianne_app_api::wire::Status;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub status: Status,
    /// An icon name the desktop app knows, or nothing.
    pub icon: Option<String>,
    pub requested: Vec<Capability>,
    pub granted: Vec<Capability>,
    pub folders: Vec<String>,
    /// Model tokens it may spend a day, and what it has spent today.
    pub daily_tokens: u64,
    pub spent_today: u64,
}

/// Every app in `grants.json`, by name.
pub fn listing(home: &Path) -> Result<Vec<AppInfo>, String> {
    let day = today();
    let mut all: Vec<AppInfo> = Grants::load(home)?
        .apps
        .into_iter()
        .map(|(id, app)| AppInfo {
            id,
            name: app.name,
            version: app.version,
            status: app.status,
            icon: app.icon,
            requested: app.requested,
            granted: app.granted,
            folders: app.projects,
            daily_tokens: app.daily_tokens.unwrap_or(DEFAULT_DAILY_TOKENS),
            spent_today: if app.spent_day == day {
                app.spent_tokens
            } else {
                0
            },
        })
        .collect();
    all.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    Ok(all)
}

#[cfg(test)]
mod tests {
    use vivianne_app_api::Manifest;

    #[test]
    fn apps_are_listed_by_name_with_their_icon_and_default_budget() {
        let home = std::env::temp_dir().join(format!("viv-applist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let mut g = super::Grants::default();
        for (id, name, icon) in [
            ("b", "Zed", Some("rocket")),
            ("a", "alpha", Some("bad icon!")),
        ] {
            let m = Manifest {
                id: id.into(),
                name: name.into(),
                version: "1".into(),
                capabilities: vec![],
                icon: icon.map(Into::into),
            };
            g.hello(&m, None, "t");
        }
        std::fs::create_dir_all(home.join("apps")).unwrap();
        g.save(&home).unwrap();
        let got = super::listing(&home).unwrap();
        assert_eq!(
            got.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
            ["alpha", "Zed"]
        );
        assert_eq!(got[0].icon, None);
        assert_eq!(got[1].icon.as_deref(), Some("rocket"));
        assert_eq!(got[0].daily_tokens, super::DEFAULT_DAILY_TOKENS);
        let _ = std::fs::remove_dir_all(&home);
    }
}
