//! A folder's dev server: whether it has one, where it stands, and starting or stopping it.

use std::path::Path;

use serde::Serialize;
use vivianne_tools::dev_server::{DEV_SERVERS, Status, detect_command};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum State {
    Stopped,
    Starting,
    Running { url: String },
    Crashed { error: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DevServer {
    /// How the project starts it.
    pub command: String,
    #[serde(flatten)]
    pub status: State,
}

/// `None` for a folder with no dev server.
#[must_use]
pub fn state(folder: &Path) -> Option<DevServer> {
    let command = detect_command(folder)?;
    let status = match DEV_SERVERS.status(&folder.display().to_string()) {
        Status::Stopped => State::Stopped,
        Status::Starting => State::Starting,
        Status::Running { url } => State::Running { url },
        Status::Crashed { error } => State::Crashed { error },
    };
    Some(DevServer { command, status })
}

/// Starts the folder's dev server when it is stopped or has failed, else stops it. What is run comes from the
/// folder's own `package.json`, never from the caller.
pub fn toggle(folder: &Path) -> Result<(), String> {
    let id = folder.display().to_string();
    if !matches!(
        DEV_SERVERS.status(&id),
        Status::Stopped | Status::Crashed { .. }
    ) {
        DEV_SERVERS.stop(&id);
        return Ok(());
    }
    let command = detect_command(folder).ok_or("This folder has no dev server.")?;
    crate::services::start_dev_server(&id, &id, &command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_folder_with_a_script_has_one_and_nothing_runs_until_asked() {
        let dir = std::env::temp_dir().join(format!("viv-dev-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let _ = std::fs::remove_file(dir.join("package.json"));
        assert_eq!(state(&dir), None);
        assert_eq!(
            toggle(&dir),
            Err("This folder has no dev server.".to_owned())
        );
        std::fs::write(dir.join("package.json"), r#"{"scripts":{"dev":"vite"}}"#).expect("written");
        let found = state(&dir).expect("a dev server");
        assert_eq!(
            (found.command.as_str(), found.status),
            ("npm run dev", State::Stopped)
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
