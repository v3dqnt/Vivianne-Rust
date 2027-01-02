//! What the Actions page needs besides GitHub: the extra repositories kept per folder, reading `owner/repo`, and
//! cleaning log lines.

use std::collections::HashMap;
use std::path::Path;

pub fn repos_file() -> std::path::PathBuf {
    vivianne_ai::paths::viv_home_path(&["agent", "git_action_repos.json"])
}

/// The repositories added beside a project's own, kept per folder.
pub fn load_repos(root: &str) -> Vec<String> {
    let all: HashMap<String, Vec<String>> = std::fs::read_to_string(repos_file())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    all.get(root).cloned().unwrap_or_default()
}

/// Changes the repositories kept for `root` and saves them.
///
/// # Errors
/// The file cannot be read or written.
pub fn change_repos(root: &str, change: impl FnOnce(&mut Vec<String>)) -> Result<(), String> {
    change_repos_at(&repos_file(), root, change)
}

fn change_repos_at(
    path: &Path,
    root: &str,
    change: impl FnOnce(&mut Vec<String>),
) -> Result<(), String> {
    let mut all: HashMap<String, Vec<String>> = vivianne_runtime::damaged::read_to_change(path)?;
    change(all.entry(root.to_owned()).or_default());
    vivianne_ai::paths::write_json_atomic(path, &all)
}

/// `owner/repo` from what was typed or pasted.
#[must_use]
pub fn parse_repo(text: &str) -> Option<String> {
    let t = text
        .trim()
        .trim_start_matches("https://github.com/")
        .trim_start_matches("http://github.com/");
    let t = t.strip_suffix(".git").unwrap_or(t);
    let valid = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    };
    let (owner, name) = t.split_once('/')?;
    (valid(owner) && valid(name)).then(|| format!("{owner}/{name}"))
}

/// A log line without the timestamp GitHub puts first.
pub fn strip_stamp(line: &str) -> &str {
    let bytes = line.as_bytes();
    // `2026-11-20T10:00:00.1234567Z `
    if bytes.len() > 28
        && bytes[4] == b'-'
        && bytes[10] == b'T'
        && let Some(end) = line.find("Z ")
    {
        return &line[end + 2..];
    }
    line
}

/// How many lines of a job's log are shown, from the end.
pub const LOG_LINES: usize = 400;

/// The last `LOG_LINES` lines of a log, cleaned, and how many lines it had in all.
pub fn log_tail(text: &str) -> (String, usize) {
    let lines: Vec<String> = text.lines().map(|l| strip_ansi(strip_stamp(l))).collect();
    let tail = lines[lines.len().saturating_sub(LOG_LINES)..].join("\n");
    (tail, lines.len())
}

/// A log line without the colour codes the runner put in it.
pub fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            // `ESC [ ... letter`
            for end in chars.by_ref() {
                if end.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_read_from_what_was_pasted() {
        assert_eq!(
            parse_repo("https://github.com/o/r.git").as_deref(),
            Some("o/r")
        );
        assert_eq!(parse_repo(" o/r ").as_deref(), Some("o/r"));
        assert_eq!(parse_repo("o/r/extra"), None);
        assert_eq!(parse_repo("not a repo"), None);
        assert_eq!(parse_repo("../x"), None);
    }

    #[test]
    fn a_long_log_keeps_its_end_and_says_how_long_it_was() {
        let long: String = (0..LOG_LINES + 5).map(|n| format!("line {n}\n")).collect();
        let (tail, total) = log_tail(&long);
        assert_eq!(total, LOG_LINES + 5);
        assert_eq!(tail.lines().count(), LOG_LINES);
        assert!(tail.starts_with("line 5"));
        assert_eq!(log_tail("one\ntwo"), ("one\ntwo".to_owned(), 2));
        assert_eq!(log_tail(""), (String::new(), 0));
    }

    #[test]
    fn log_lines_lose_their_colour_codes() {
        assert_eq!(
            strip_ansi("\u{1b}[0m\u{1b}[31m-    let x\u{1b}[0m"),
            "-    let x"
        );
        assert_eq!(strip_ansi("plain"), "plain");
    }

    #[test]
    fn log_lines_lose_their_timestamp() {
        assert_eq!(
            strip_stamp("2026-11-20T10:00:00.1234567Z build ok"),
            "build ok"
        );
        assert_eq!(strip_stamp("plain"), "plain");
    }
}

#[cfg(test)]
mod kept_tests {
    use std::path::PathBuf;

    use super::*;

    /// Holds `path` so it cannot be read, while a rename over it would still succeed.
    fn unreadable(path: &Path) -> impl Drop {
        // The fields are only read where unlocking needs them.
        #[allow(dead_code)]
        struct Held(std::fs::File, PathBuf);
        impl Drop for Held {
            fn drop(&mut self) {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt as _;
                    let _ =
                        std::fs::set_permissions(&self.1, std::fs::Permissions::from_mode(0o600));
                }
            }
        }
        let mut open = std::fs::OpenOptions::new();
        open.read(true);
        // Share delete only: a second reader is refused.
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut open, 4);
        let file = open.open(path).expect("held");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0)).expect("locked");
        }
        Held(file, path.to_owned())
    }

    #[test]
    fn watched_repositories_are_kept_when_their_file_is_damaged_or_unreadable() {
        let dir = std::env::temp_dir().join(format!("viv-repos-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = dir.join("repos.json");
        let add = || change_repos_at(&file, "/p", |r| r.push("o/r".to_owned()));
        std::fs::write(&file, "not json").expect("written");
        add().expect("saves over a damaged file");
        let aside = dir.join("repos.json.damaged");
        assert_eq!(std::fs::read(aside).expect("kept"), b"not json");
        let before = std::fs::read(&file).expect("read");
        let held = unreadable(&file);
        let said = add();
        drop(held);
        assert!(said.is_err());
        assert_eq!(std::fs::read(&file).expect("read"), before);
        let _ = std::fs::remove_dir_all(dir);
    }
}
