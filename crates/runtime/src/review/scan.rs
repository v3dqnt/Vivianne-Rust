//! What to look at before a commit, found in the lines about to be committed: debugging left behind and things shaped
//! like secrets. Only added lines are read. A finding says where and what kind it is, never the text itself, so a
//! secret is not copied into the screen, a thread or a log.

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use super::prompt;

/// Spots kept of each kind: more than a person will read.
const MOST: usize = 50;

/// One line, by place and kind. The line's text is never kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Spot {
    pub path: String,
    pub line: u32,
    pub kind: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Scan {
    /// Debug statements, test filters and merge markers.
    pub debug: Vec<Spot>,
    /// Lines and files shaped like keys, tokens, private keys or passwords.
    pub secrets: Vec<Spot>,
    /// There were more than are listed.
    pub more: bool,
}

static PASSWORD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r#"(?i)(password|passwd|secret|api[_-]?key|access[_-]?token|auth[_-]?token)\w*["']?\s*[:=]\s*["'][^"'\s]{8,}["']"#).ok()
});

const DEBUG: [(&str, &str); 10] = [
    ("console.log(", "a console.log"),
    ("console.debug(", "a console.debug"),
    ("debugger;", "a debugger statement"),
    ("dbg!(", "a dbg! call"),
    ("pdb.set_trace(", "a debugger call"),
    ("breakpoint()", "a breakpoint call"),
    ("binding.pry", "a debugger call"),
    (".only(", "a test filter (only)"),
    ("<<<<<<< ", "a merge marker"),
    (">>>>>>> ", "a merge marker"),
];

fn debug_kind(text: &str) -> Option<&'static str> {
    let trimmed = text.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with('#') || trimmed.starts_with('*') {
        return None;
    }
    if trimmed == "debugger" {
        return Some("a debugger statement");
    }
    DEBUG
        .iter()
        .find(|(needle, _)| text.contains(needle))
        .map(|(_, kind)| *kind)
}

fn secret_kind(text: &str) -> Option<&'static str> {
    if text.contains("PRIVATE KEY-----") {
        return Some("a private key");
    }
    if PASSWORD.as_ref().is_some_and(|re| re.is_match(text)) {
        return Some("a password or key written into the code");
    }
    vivianne_tools::computer::looks_like_secret(text).then_some("an access token or key")
}

/// The first number of `+c,d` in `@@ -a,b +c,d @@`.
fn hunk_start(header: &str) -> Option<u32> {
    let after = header.split_once('+')?.1;
    after
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

fn keep(spots: &mut Vec<Spot>, more: &mut bool, spot: Spot) {
    if spots.len() < MOST {
        spots.push(spot);
    } else {
        *more = true;
    }
}

/// The added lines of `diff` (git's unified form), read for what should not be committed.
#[must_use]
pub fn scan(diff: &str) -> Scan {
    let mut found = Scan::default();
    for (path, section) in prompt::sections(diff) {
        let base = path.rsplit('/').next().unwrap_or(&path);
        let lock = prompt::withheld(&path) && !crate::edits::secret_name(base);
        if lock || path.contains(".min.") {
            continue;
        }
        let mut more = false;
        if crate::edits::secret_name(base)
            && !base.ends_with(".example")
            && !base.ends_with(".sample")
        {
            keep(
                &mut found.secrets,
                &mut more,
                Spot {
                    path: path.clone(),
                    line: 1,
                    kind: "a file that holds secrets",
                },
            );
        }
        let mut now = 0_u32;
        for text in section.lines() {
            if text.starts_with("@@") {
                now = hunk_start(text).unwrap_or(1);
            } else if text.starts_with("+++") || text.starts_with("---") || now == 0 {
                // A header line, or a line before the first hunk: not a line of the file.
            } else if let Some(added) = text.strip_prefix('+') {
                if let Some(kind) = secret_kind(added) {
                    keep(
                        &mut found.secrets,
                        &mut more,
                        Spot {
                            path: path.clone(),
                            line: now,
                            kind,
                        },
                    );
                } else if let Some(kind) = debug_kind(added) {
                    keep(
                        &mut found.debug,
                        &mut more,
                        Spot {
                            path: path.clone(),
                            line: now,
                            kind,
                        },
                    );
                }
                now += 1;
            } else if !text.starts_with('-') {
                now += 1;
            }
        }
        found.more |= more;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";

    fn diff(path: &str, lines: &[&str]) -> String {
        let body: String = lines.iter().flat_map(|l| [*l, "\n"]).collect();
        format!(
            "diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1,2 +10,3 @@\n{body}"
        )
    }

    #[test]
    fn a_secret_is_found_by_place_and_kind_and_its_value_is_never_kept() {
        let password = "hunter2hunter2";
        let text = diff(
            "src/a.rs",
            &[
                " ctx",
                &format!("+let t = \"{TOKEN}\";"),
                &format!("+password = \"{password}\""),
                "+fine",
            ],
        );
        let found = scan(&text);
        let places: Vec<(u32, &str)> = found.secrets.iter().map(|s| (s.line, s.kind)).collect();
        assert_eq!(
            places,
            [
                (11, "an access token or key"),
                (12, "a password or key written into the code")
            ]
        );
        let said = serde_json::to_string(&found).unwrap_or_default();
        assert!(!said.contains(TOKEN) && !said.contains(password), "{said}");
    }

    #[test]
    fn debugging_left_behind_is_found_but_comments_removed_lines_and_locks_are_not() {
        let text = format!(
            "{}{}",
            diff(
                "app/a.ts",
                &[
                    "+console.log(x)",
                    "+// console.log(y)",
                    "-console.log(z)",
                    "+debugger",
                    "+ok"
                ]
            ),
            diff("Cargo.lock", &[&format!("+{TOKEN}")]),
        );
        let found = scan(&text);
        let places: Vec<(u32, &str)> = found.debug.iter().map(|s| (s.line, s.kind)).collect();
        assert_eq!(
            places,
            [(10, "a console.log"), (12, "a debugger statement")]
        );
        assert!(found.secrets.is_empty());
    }

    #[test]
    fn a_secrets_file_is_named_but_an_example_is_not() {
        let text = format!(
            "{}{}",
            diff("config/.env", &["+A=1"]),
            diff(".env.example", &["+A="])
        );
        let found = scan(&text);
        assert_eq!(found.secrets.len(), 1);
        assert_eq!(found.secrets[0].path, "config/.env");
    }

    #[test]
    fn a_long_list_is_cut_and_says_so() {
        let lines: Vec<String> = (0..80).map(|_| "+console.log(1)".to_owned()).collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let found = scan(&diff("a.js", &refs));
        assert_eq!((found.debug.len(), found.more), (MOST, true));
    }
}
