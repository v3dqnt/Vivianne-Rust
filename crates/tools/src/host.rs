#![allow(clippy::pedantic)] // stand-in: mirrors the original signatures

//! What the copied tools need from the old app, in one place: where files live under `~/.viv`, the settings
//! file, an atomic write, and the two seams the new runtime has not filled yet (the running thread, and
//! whether a project folder is trusted). Each seam answers "none"/`false` today; the copied code already
//! handles that.

use std::path::{Path, PathBuf};

/// `~/.viv`.
pub fn viv_home() -> Result<PathBuf, String> {
    // `VIV_HOME` replaces `~/.viv`. It must be an absolute folder that is not a root or the home folder itself, so
    // a typo cannot make the app write into the wrong place.
    if let Some(custom) = std::env::var_os("VIV_HOME").map(PathBuf::from)
        && custom.is_absolute()
        && custom.parent().is_some()
        && !is_home_folder(&custom)
    {
        return Ok(custom);
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or_else(|| "no home folder".to_owned())?;
    Ok(home.join(".viv"))
}

fn is_home_folder(path: &Path) -> bool {
    ["USERPROFILE", "HOME"]
        .iter()
        .filter_map(std::env::var_os)
        .any(|h| Path::new(&h) == path)
}

/// A path under `~/.viv`, e.g. `viv_home_path(&["repo-cache"])`.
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

/// The user's settings file, read as it is on disk.
pub async fn read_settings_json() -> serde_json::Value {
    let path = viv_home_path(&["agent", "settings.json"]);
    match tokio::fs::read_to_string(path).await {
        Ok(text) => serde_json::from_str(&text).unwrap_or(serde_json::Value::Null),
        Err(_) => serde_json::Value::Null,
    }
}

/// Longest text a tool hands back when it has no tighter limit of its own.
pub const MAX_UNBOUNDED_TOOL_CHARS: usize = 64 * 1024;

/// `text` cut to at most `max` characters, with a note saying so.
pub fn clip_tool_text(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max).collect();
    format!(
        "{kept}
… (clipped at {max} characters)"
    )
}

/// Write `content` to `path` through a temp file and a rename.
pub fn write_session_file_atomic(path: &Path, content: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, content).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Where the folders the person has trusted are listed: in their own `~/.viv`, never in a project, so a repository
/// cannot trust itself.
fn trust_file() -> PathBuf {
    viv_home_path(&["agent", "trusted_projects.json"])
}

/// A folder as the trust list keeps it: canonical, so `a/../b`, a symlink or another spelling is the same folder.
fn trust_key(project: &Path) -> Option<String> {
    let canonical = std::fs::canonicalize(project).ok()?;
    let text = canonical.to_string_lossy().replace('\\', "/");
    Some(if cfg!(windows) {
        text.to_lowercase()
    } else {
        text
    })
}

fn trusted_list_at(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default()
}

/// Has the person trusted this project folder, or one that holds it? Until they do, nothing the project ships runs
/// on its own: its language servers, its `node_modules/.bin` and `.venv` programs, its own checkers, and the
/// language servers that run project code (rust-analyzer's build scripts and proc macros).
pub fn project_trusted(project: &str) -> bool {
    project_trusted_at(&trust_file(), Path::new(project))
}

fn project_trusted_at(file: &Path, project: &Path) -> bool {
    let Some(key) = trust_key(project) else {
        return false;
    };
    trusted_list_at(file).iter().any(|t| {
        key == *t
            || key
                .strip_prefix(t.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// Trusts (or stops trusting) a project folder. Only the person does this, from the app or `viv trust`: no tool
/// and no file in a project calls it.
///
/// # Errors
/// When the folder is not there or the list can't be written.
pub fn set_project_trusted(project: &str, trusted: bool) -> Result<(), String> {
    set_project_trusted_at(&trust_file(), Path::new(project), trusted)
}

fn set_project_trusted_at(file: &Path, project: &Path, trusted: bool) -> Result<(), String> {
    let key =
        trust_key(project).ok_or_else(|| format!("{} is not a folder here", project.display()))?;
    let mut list = trusted_list_at(file);
    list.retain(|t| *t != key);
    if trusted {
        list.push(key);
        list.sort();
    }
    let text = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    write_session_file_atomic(file, &text)
}

#[cfg(test)]
mod trust_tests {
    use super::*;

    #[test]
    fn a_folder_is_trusted_only_once_the_person_says_so_and_its_sub_folders_with_it() {
        let dir = std::env::temp_dir().join(format!("viv-trust-{}", std::process::id()));
        let project = dir.join("proj");
        let sibling = dir.join("proj-evil");
        std::fs::create_dir_all(project.join("sub")).expect("a folder");
        std::fs::create_dir_all(&sibling).expect("a folder");
        let file = dir.join("trusted.json");
        assert!(!project_trusted_at(&file, &project));
        set_project_trusted_at(&file, &project, true).expect("kept");
        assert!(project_trusted_at(&file, &project));
        assert!(project_trusted_at(&file, &project.join("sub")));
        assert!(project_trusted_at(&file, &project.join("sub").join("..")));
        assert!(
            !project_trusted_at(&file, &sibling),
            "a name that only starts the same is another folder"
        );
        set_project_trusted_at(&file, &project, false).expect("kept");
        assert!(!project_trusted_at(&file, &project));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Which thread the current turn belongs to. None until the runtime tells the tools.
pub fn turn_thread() -> Option<String> {
    None
}

/// The app handle for delivering notes into a thread. The new runtime has none yet.
#[derive(Debug)]
pub struct AppHandle;

pub fn app() -> Option<AppHandle> {
    None
}

/// Hand a note to a running thread.
pub async fn deliver_if_running(
    _app: &AppHandle,
    _thread: &str,
    _note: &str,
) -> Result<(), String> {
    Err("no running thread".to_owned())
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
