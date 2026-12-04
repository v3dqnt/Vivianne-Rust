//! What the Actions page needs besides GitHub: the extra repositories kept per folder, reading `owner/repo`, and
//! cleaning log lines.

use std::collections::HashMap;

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

pub fn save_repos(root: &str, repos: &[String]) {
    let mut all: HashMap<String, Vec<String>> = std::fs::read_to_string(repos_file())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    all.insert(root.to_owned(), repos.to_vec());
    if let Ok(text) = serde_json::to_string(&all) {
        if let Some(folder) = repos_file().parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(repos_file(), text);
    }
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
