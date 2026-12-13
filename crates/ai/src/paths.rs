//! Where the provider layer keeps its files: under `~/.viv`, where the old app
//! kept them, so existing data is read in place. This never renames or moves
//! anything (ADR 0014).

use std::path::{Path, PathBuf};

use serde::Serialize;

/// `~/.viv`.
pub fn viv_home() -> Result<PathBuf, String> {
    // `VIV_HOME` replaces `~/.viv`. It must be an absolute folder that is not a root or the home folder itself, so
    // a typo cannot make the app write into the wrong place.
    if let Some(custom) = std::env::var_os("VIV_HOME").map(PathBuf::from) {
        if custom.is_absolute() && custom.parent().is_some() && !is_home_folder(&custom) {
            return Ok(custom);
        }
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or_else(|| "no home folder".to_owned())?;
    Ok(home.join(".viv"))
}

/// `~/.viv/agent` (settings, usage and sessions), created if missing.
pub fn viv_agent_dir() -> Result<PathBuf, String> {
    let dir = viv_home()?.join("agent");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config directory: {e}"))?;
    Ok(dir)
}

fn is_home_folder(path: &std::path::Path) -> bool {
    ["USERPROFILE", "HOME"]
        .iter()
        .filter_map(std::env::var_os)
        .any(|h| std::path::Path::new(&h) == path)
}

/// A path under `~/.viv`, e.g. `viv_home_path(&["chatgpt"])`.
#[must_use]
pub fn viv_home_path(parts: &[&str]) -> PathBuf {
    // With no home folder, a folder of this user's own in the temp folder, never one shared by every user.
    let mut path = viv_home().unwrap_or_else(|_| {
        let user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "user".to_owned());
        let user: String = user.chars().filter(char::is_ascii_alphanumeric).collect();
        std::env::temp_dir().join(format!(".viv-{user}"))
    });
    for part in parts {
        path.push(part);
    }
    path
}

/// Write `value` as JSON through a temp file and a rename, so a crash never
/// leaves half a file.
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Writes a file only its owner can read (`0600` on Unix; on Windows a file under the home folder already inherits a
/// user-only ACL), through a temp file and a rename, and keeps its folder owner-only (`0700`) on Unix.
///
/// # Errors
/// When the file or its folder can't be written.
pub fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        }
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    let written = (|| {
        let mut file = open.open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_json_write_replaces_the_file_and_leaves_no_temp_behind() {
        let dir = std::env::temp_dir().join(format!("viv-ai-paths-{}", std::process::id()));
        let file = dir.join("a.json");
        write_json_atomic(&file, &serde_json::json!({"n": 1})).unwrap();
        write_json_atomic(&file, &serde_json::json!({"n": 2})).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains('2'));
        assert!(!file.with_extension("tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn home_paths_live_under_dot_viv() {
        assert!(viv_home_path(&["chatgpt"]).ends_with(Path::new(".viv").join("chatgpt")));
    }
}
