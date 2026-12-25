//! Which app owns which session, kept in `<home>/apps/sessions.json`, so an app can continue a conversation after
//! the server restarted (the conversation itself is an ordinary saved thread).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

/// One writer at a time: two session starts must not lose each other's record.
static WRITE: Mutex<()> = Mutex::new(());

fn file(home: &Path) -> std::path::PathBuf {
    home.join("apps").join("sessions.json")
}

fn load(home: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(file(home))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Records that `app` owns `session`.
pub fn remember(home: &Path, session: &str, app: &str) {
    let _one = WRITE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut all = load(home);
    all.insert(session.to_owned(), app.to_owned());
    let _ = std::fs::create_dir_all(home.join("apps"));
    if let Ok(text) = serde_json::to_string(&all) {
        let _ = std::fs::write(file(home), text);
    }
}

/// Whether `session` was started by `app`, in this run of the server or an earlier one.
#[must_use]
pub fn owned_by(home: &Path, session: &str, app: &str) -> bool {
    load(home).get(session).is_some_and(|a| a == app)
}

/// Forgets what `app` owns (it was revoked).
pub fn forget_app(home: &Path, app: &str) {
    let _one = WRITE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut all = load(home);
    all.retain(|_, a| a != app);
    if let Ok(text) = serde_json::to_string(&all) {
        let _ = std::fs::write(file(home), text);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_session_is_known_to_its_app_across_restarts_and_forgotten_on_revoke() {
        let h = std::env::temp_dir().join(format!("viv-sess-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        super::remember(&h, "app-1", "kit");
        assert!(super::owned_by(&h, "app-1", "kit"));
        assert!(!super::owned_by(&h, "app-1", "other"));
        assert!(!super::owned_by(&h, "app-2", "kit"));
        super::forget_app(&h, "kit");
        assert!(!super::owned_by(&h, "app-1", "kit"));
        let _ = std::fs::remove_dir_all(&h);
    }
}
