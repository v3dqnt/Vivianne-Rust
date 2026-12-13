//! Reading a project folder on this computer before it is published: what it is called and says about itself, its
//! GitHub repository, the commit to publish, and what in that commit would need looking at. Only files committed at
//! `HEAD` are read (through git, so ignored files such as `.env` and `node_modules` are never touched), and the commit
//! must be on a pushed branch, so the service can read the same files. What is found here is sent with the request
//! and can only add to what the service finds itself.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use serde::Serialize;
use vivianne_projects::repository;
use vivianne_projects::review::{
    Finding, MARKER, MAX_FINDINGS, Severity, path_finding, script_finding,
};

/// Files read for their contents: at most this many, each at most this large.
const MOST_FILES: usize = 4000;
const MOST_BYTES: u64 = 512 * 1024;
/// A line this long that also runs decoded text is packed code.
const PACKED_LINE: usize = 3000;
const DESCRIPTION: usize = 1500;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scanned {
    pub folder: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    /// `owner/name` on github.com, from the `origin` remote.
    pub repository: Option<String>,
    /// The commit at `HEAD`.
    pub sha: Option<String>,
    /// `HEAD` is on a branch the remote has.
    pub pushed: bool,
    /// The `.vivianne` file at `HEAD` names a project: its text.
    pub marker: Option<String>,
    pub findings: Vec<Finding>,
    /// What stops publishing from here, said plainly.
    pub problems: Vec<String>,
}

impl Scanned {
    /// Something here must be fixed before it is sent.
    #[must_use]
    pub fn blocked(&self) -> bool {
        !self.problems.is_empty() || self.findings.iter().any(|f| f.severity == Severity::Block)
    }
}

fn git(folder: &Path, args: &[&str]) -> Option<String> {
    let out = vivianne_tools::proc::git_std(true)
        .arg("-C")
        .arg(folder)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Reads `folder`. Never fails: what could not be read is said in `problems`.
#[must_use]
pub fn scan(folder: &Path) -> Scanned {
    let mut found = Scanned {
        folder: folder.display().to_string(),
        name: folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        ..Scanned::default()
    };
    if !folder.is_dir() {
        found.problems.push("That folder isn't there.".to_owned());
        return found;
    }
    found.sha = git(folder, &["rev-parse", "--verify", "HEAD"]);
    let Some(sha) = found.sha.clone() else {
        found
            .problems
            .push("This folder isn't a git repository with a commit yet.".to_owned());
        return found;
    };
    found.repository =
        git(folder, &["remote", "get-url", "origin"]).and_then(|url| repository::parse(&url));
    if found.repository.is_none() {
        found.problems.push(
            "Its origin remote isn't a GitHub repository. Push it to GitHub first.".to_owned(),
        );
    }
    found.pushed =
        git(folder, &["branch", "-r", "--contains", &sha]).is_some_and(|b| !b.is_empty());
    if found.repository.is_some() && !found.pushed {
        found.problems.push(
            "The latest commit isn't pushed. Push it, so the service can read the same files."
                .to_owned(),
        );
    }
    let files = listed(folder);
    for (path, size) in &files {
        found.findings.extend(path_finding(path, *size));
    }
    let wanted: Vec<&str> = files
        .iter()
        .filter(|(path, size)| *size <= MOST_BYTES && readable(path))
        .take(MOST_FILES)
        .map(|(path, _)| path.as_str())
        .collect();
    read_each(folder, &wanted, |path, text| {
        found.findings.extend(content_findings(path, text));
        match path {
            "package.json" => {
                meta_from_package(&mut found, text);
                for (name, command) in install_scripts(text) {
                    found.findings.extend(script_finding(&name, &command));
                }
            }
            "Cargo.toml" => meta_from_cargo(&mut found, text),
            MARKER => found.marker = Some(text.trim().to_owned()),
            _ if path.eq_ignore_ascii_case("readme.md") && found.description.is_empty() => {
                found.description = description_of(text);
            }
            _ => {}
        }
    });
    found.findings.truncate(MAX_FINDINGS);
    found
}

/// Every file committed at `HEAD`, with its size.
fn listed(folder: &Path) -> Vec<(String, u64)> {
    git(folder, &["ls-tree", "-r", "-l", "-z", "HEAD"])
        .map(|text| {
            text.split('\0')
                .filter_map(|entry| {
                    // `<mode> blob <id> <size>\t<path>`
                    let (head, path) = entry.split_once('\t')?;
                    let mut parts = head.split_whitespace();
                    let kind = parts.nth(1)?;
                    let size = parts.nth(1)?.parse().ok()?;
                    (kind == "blob").then(|| (path.to_owned(), size))
                })
                .collect()
        })
        .unwrap_or_default()
}

const TEXT: &[&str] = &[
    "rs", "toml", "json", "js", "mjs", "cjs", "ts", "tsx", "jsx", "py", "sh", "ps1", "bat", "cmd",
    "rb", "go", "java", "kt", "swift", "c", "h", "cpp", "cs", "php", "lua", "yml", "yaml", "md",
    "txt", "cfg", "ini", "env", "html", "vue", "svelte",
];

fn readable(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == MARKER
        || name.starts_with(".env")
        || name
            .rsplit_once('.')
            .is_some_and(|(_, ext)| TEXT.contains(&ext.to_ascii_lowercase().as_str()))
}

/// Hands each file's text at `HEAD` to `each`, read with one `git cat-file`.
fn read_each(folder: &Path, paths: &[&str], mut each: impl FnMut(&str, &str)) {
    let Ok(mut child) = vivianne_tools::proc::git_std(true)
        .arg("-C")
        .arg(folder)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        return;
    };
    let asked: Vec<String> = paths.iter().map(|p| format!("HEAD:{p}\n")).collect();
    let writer = std::thread::spawn(move || {
        for line in asked {
            if input.write_all(line.as_bytes()).is_err() {
                break;
            }
        }
    });
    let mut reader = BufReader::new(output);
    for path in paths {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 {
            break;
        }
        // `<id> blob <size>`, or `<name> missing`.
        let Some(size) = header
            .split_whitespace()
            .nth(2)
            .and_then(|s| s.parse::<u64>().ok())
        else {
            continue;
        };
        let mut body = Vec::new();
        if (&mut reader).take(size + 1).read_to_end(&mut body).is_err() {
            break;
        }
        body.truncate(usize::try_from(size).unwrap_or(0));
        if let Ok(text) = std::str::from_utf8(&body) {
            each(path, text);
        }
    }
    let _ = writer.join();
    let _ = child.wait();
}

/// A run of `len` or more characters of `allowed` right after `prefix`, not inside a longer word.
fn token_after(text: &str, prefix: &str, len: usize, allowed: impl Fn(char) -> bool) -> bool {
    text.match_indices(prefix).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        if before.is_some_and(|c| c.is_ascii_alphanumeric()) {
            return false;
        }
        text[at + prefix.len()..]
            .chars()
            .take_while(|c| allowed(*c))
            .count()
            >= len
    })
}

/// What a file's text would need looking at: keys and tokens, miners, packed code that runs what it decodes.
#[must_use]
pub fn content_findings(path: &str, text: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut say = |severity, what: &str| {
        found.push(Finding {
            severity,
            path: path.to_owned(),
            what: what.to_owned(),
        });
    };
    let upper = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    if text.contains("-----BEGIN") && text.contains("PRIVATE KEY-----") {
        say(Severity::Block, "a private key");
    }
    let tokens = token_after(text, "AKIA", 16, upper)
        || token_after(text, "ghp_", 36, word)
        || token_after(text, "github_pat_", 60, word)
        || token_after(text, "xoxb-", 20, word)
        || token_after(text, "xoxp-", 20, word)
        || token_after(text, "AIza", 35, word)
        || token_after(text, "sk-ant-", 40, word)
        || token_after(text, "sk-proj-", 40, word)
        || token_after(text, "sk_live_", 20, word);
    if tokens {
        say(Severity::Block, "what looks like a key or token");
    }
    if text.contains("stratum+tcp://") || text.contains("stratum+ssl://") {
        say(Severity::Review, "a mining pool address");
    }
    let packed = text.lines().any(|line| {
        line.len() > PACKED_LINE
            && [
                "eval(",
                "atob(",
                "Function(",
                "exec(",
                "fromCharCode",
                "b64decode",
            ]
            .iter()
            .any(|runs| line.contains(runs))
    });
    if packed {
        say(
            Severity::Review,
            "a long packed line that runs what it decodes",
        );
    }
    found
}

fn install_scripts(text: &str) -> Vec<(String, String)> {
    let Ok(package) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    [
        "preinstall",
        "install",
        "postinstall",
        "prepare",
        "prepublish",
    ]
    .into_iter()
    .filter_map(|name| {
        Some((
            name.to_owned(),
            package["scripts"][name].as_str()?.to_owned(),
        ))
    })
    .collect()
}

fn meta_from_package(found: &mut Scanned, text: &str) {
    let Ok(package) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    if let Some(name) = package["name"].as_str() {
        name.trim_start_matches('@')
            .replace('/', " ")
            .clone_into(&mut found.name);
    }
    if let Some(about) = package["description"].as_str() {
        about.trim().clone_into(&mut found.summary);
    }
}

fn meta_from_cargo(found: &mut Scanned, text: &str) {
    let mut in_package = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_package) else {
            continue;
        };
        let value = value.trim().trim_matches('"');
        match key.trim() {
            "name" if !value.is_empty() => value.clone_into(&mut found.name),
            "description" if found.summary.is_empty() => value.clone_into(&mut found.summary),
            _ => {}
        }
    }
}

/// The README's opening prose: headings, badges, pictures and markup left out.
fn description_of(readme: &str) -> String {
    let mut kept = String::new();
    for line in readme.lines().map(str::trim) {
        let noise = line.starts_with('#')
            || line.starts_with("[![")
            || line.starts_with("![")
            || line.starts_with('<')
            || line.starts_with("```")
            || line.starts_with("---");
        if noise {
            if !kept.is_empty() && line.starts_with('#') {
                break;
            }
            continue;
        }
        if line.is_empty() {
            if !kept.is_empty() && !kept.ends_with("\n\n") {
                kept.push_str("\n\n");
            }
            continue;
        }
        if !kept.is_empty() && !kept.ends_with('\n') {
            kept.push(' ');
        }
        kept.push_str(line);
        if kept.len() > DESCRIPTION {
            break;
        }
    }
    kept.trim().chars().take(DESCRIPTION).collect()
}

/// Writes the `.vivianne` file naming `project` into `folder`, for the person to commit and push.
///
/// # Errors
/// The file could not be written.
pub fn write_marker(folder: &Path, project: &str) -> Result<(), String> {
    let text = format!(
        "{project}\n# This file names the Vivianne project this repository is published as. Keep it committed.\n"
    );
    std::fs::write(folder.join(MARKER), text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_packed_code_are_found_and_ordinary_code_is_not() {
        let key = format!("let k = \"AKIA{}\";", "ABCDEFGHIJKLMNOP");
        assert_eq!(content_findings("a.rs", &key)[0].severity, Severity::Block);
        assert!(content_findings("a.rs", "let risk_level = \"sk-\"; // AKIAshort").is_empty());
        let packed = format!("eval(atob(\"{}\"))", "A".repeat(PACKED_LINE));
        assert_eq!(
            content_findings("x.js", &packed)[0].severity,
            Severity::Review
        );
        assert!(content_findings("x.js", &"a".repeat(PACKED_LINE + 10)).is_empty());
    }

    #[test]
    fn a_readme_gives_its_opening_prose() {
        let readme = "# Name\n[![ci](x)](y)\n\nDraws charts\nfrom data.\n\nSecond part.\n\n## Install\nnpm i";
        assert_eq!(
            description_of(readme),
            "Draws charts from data.\n\nSecond part."
        );
    }

    #[test]
    fn a_folder_that_is_not_a_repository_says_so() {
        let dir = std::env::temp_dir().join(format!("viv-scan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let found = scan(&dir);
        assert!(found.blocked());
        assert!(found.sha.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn package_and_cargo_names_are_read() {
        let mut found = Scanned::default();
        meta_from_cargo(
            &mut found,
            "[package]\nname = \"charts\"\ndescription = \"Draws\"\n[dependencies]\nname = \"x\"",
        );
        assert_eq!(
            (found.name.as_str(), found.summary.as_str()),
            ("charts", "Draws")
        );
        meta_from_package(
            &mut found,
            r#"{ "name": "@acme/plot", "description": "Plots" }"#,
        );
        assert_eq!(found.name, "acme plot");
    }
}
