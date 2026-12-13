//! The hosts named in the user's OpenSSH config (`~/.ssh/config` and the files it `Include`s), offered when adding a
//! machine so that one is picked instead of typed. Only plain names are offered: a pattern (`*`, `?`, `!`) is a rule
//! for many hosts, not one to connect to. Nothing here is written; OpenSSH keeps doing the connecting.

use std::path::{Path, PathBuf};

/// One `Host` entry.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ConfigHost {
    /// What to connect to: the alias itself.
    pub name: String,
    pub user: Option<String>,
    pub hostname: Option<String>,
}

/// How many `Include`s deep are followed, so a file that includes itself ends.
const MOST_DEPTH: usize = 8;

/// The hosts in `text`, a config read from `dir` (where relative `Include` paths start). `read` gives a file's text.
#[must_use]
pub fn hosts_in(text: &str, dir: &Path, read: &dyn Fn(&Path) -> Option<String>) -> Vec<ConfigHost> {
    let mut found = Vec::new();
    collect(text, dir, read, 0, &mut found);
    let mut seen = std::collections::HashSet::new();
    found.retain(|h: &ConfigHost| seen.insert(h.name.clone()));
    found
}

fn collect(
    text: &str,
    dir: &Path,
    read: &dyn Fn(&Path) -> Option<String>,
    depth: usize,
    found: &mut Vec<ConfigHost>,
) {
    // The hosts the lines below a `Host` line apply to; none under `Match`.
    let mut current: Vec<usize> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once(|c: char| c.is_whitespace() || c == '=') {
            Some((k, v)) => (
                k.to_ascii_lowercase(),
                v.trim().trim_start_matches('=').trim(),
            ),
            None => continue,
        };
        match key.as_str() {
            "host" => {
                current.clear();
                for name in value.split_whitespace() {
                    if name.contains(['*', '?', '!']) {
                        continue;
                    }
                    found.push(ConfigHost {
                        name: name.to_owned(),
                        user: None,
                        hostname: None,
                    });
                    current.push(found.len() - 1);
                }
            }
            "match" => current.clear(),
            "user" | "hostname" => {
                for &at in &current {
                    let slot = if key == "user" {
                        &mut found[at].user
                    } else {
                        &mut found[at].hostname
                    };
                    slot.get_or_insert_with(|| value.to_owned());
                }
            }
            "include" if depth < MOST_DEPTH => {
                for pattern in value.split_whitespace() {
                    for file in expand(pattern, dir) {
                        if let Some(text) = read(&file) {
                            collect(&text, dir, read, depth + 1, found);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// An `Include` path: `~` is the home folder, a relative one starts in `dir`, and a `*` in the file name matches.
fn expand(pattern: &str, dir: &Path) -> Vec<PathBuf> {
    let path = match pattern.strip_prefix("~/") {
        Some(rest) => dirs_home().map_or_else(|| dir.join(rest), |home| home.join(rest)),
        None if Path::new(pattern).is_absolute() => PathBuf::from(pattern),
        None => dir.join(pattern),
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !name.contains('*') {
        return vec![path];
    }
    let (before, after) = name.split_once('*').unwrap_or((&name, ""));
    let mut files: Vec<PathBuf> = path
        .parent()
        .and_then(|p| std::fs::read_dir(p).ok())
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            let n = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            n.starts_with(before) && n.ends_with(after) && p.is_file()
        })
        .collect();
    files.sort();
    files
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// The hosts in this user's `~/.ssh/config`; none when there is no such file.
#[must_use]
pub fn hosts() -> Vec<ConfigHost> {
    let Some(dir) = dirs_home().map(|h| h.join(".ssh")) else {
        return Vec::new();
    };
    let read = |p: &Path| std::fs::read_to_string(p).ok();
    read(&dir.join("config")).map_or_else(Vec::new, |text| hosts_in(&text, &dir, &read))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_hosts_are_offered_with_their_user_and_address_and_patterns_are_not() {
        let config = "\
# mine
Host build box2
    HostName 10.0.0.5
    User ci
Host *.internal !secret
    User nobody
Host=gpu
  User = me
Match host gpu
  User other
Include extra/*.conf
Host build
  User later
";
        let read = |p: &Path| {
            (p.file_name().is_some_and(|n| n == "a.conf"))
                .then(|| "Host from-include\n  HostName inc.example.com\n".to_owned())
        };
        let dir = std::env::temp_dir().join(format!("viv-sshcfg-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("extra")).expect("a folder");
        std::fs::write(dir.join("extra").join("a.conf"), "").expect("a file");
        let found = hosts_in(config, &dir, &read);
        let _ = std::fs::remove_dir_all(&dir);
        let host = |name: &str, user: Option<&str>, hostname: Option<&str>| ConfigHost {
            name: name.to_owned(),
            user: user.map(str::to_owned),
            hostname: hostname.map(str::to_owned),
        };
        assert_eq!(
            found,
            [
                host("build", Some("ci"), Some("10.0.0.5")),
                host("box2", Some("ci"), Some("10.0.0.5")),
                host("gpu", Some("me"), None),
                host("from-include", None, Some("inc.example.com")),
            ]
        );
    }

    #[test]
    fn a_config_that_includes_itself_ends() {
        let read = |_: &Path| Some("Include self\nHost loop\n".to_owned());
        let found = hosts_in("Include self\n", Path::new("."), &read);
        assert_eq!(found.len(), 1);
    }
}
