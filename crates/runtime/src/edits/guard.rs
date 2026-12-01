//! Which files of a project may be read into its history, and which folders may have one at all. A file that is not
//! let through here is never opened: it may hold a secret.

use std::collections::HashSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Names asked of git at once.
const ASKED: usize = 200;
/// Folders never recorded outside a repository, where there are no ignore rules to ask.
const SKIPPED: [&str; 9] = [
    ".git",
    "target",
    "node_modules",
    ".ssh",
    ".aws",
    ".gnupg",
    ".kube",
    ".azure",
    ".viv",
];

/// Whether a file's name says it holds keys. Only asked outside a repository, where nothing else says so.
fn secret_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let ends = [".env", ".pem", ".key", ".p12", ".pfx", ".jks", ".keystore"];
    let whole = [
        "id_rsa",
        "id_dsa",
        "id_ecdsa",
        "id_ed25519",
        ".netrc",
        ".npmrc",
        ".pypirc",
        "credentials",
        "credentials.json",
        "secrets.json",
    ];
    name.starts_with(".env")
        || ends.iter().any(|end| name.ends_with(end))
        || whole.contains(&name.as_str())
}

/// A folder holding too much of the machine to record: a drive's root, the person's own folder, or one above it.
pub(super) fn too_broad(root: &Path, home: Option<&Path>) -> bool {
    root.parent().is_none() || home.is_some_and(|home| home.starts_with(root))
}

/// Whether the way to `name` goes through a link, or into a repository of its own.
fn leaves(root: &Path, name: &str) -> bool {
    let mut path = root.to_path_buf();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        // A junction is a link here too. The file itself being one is dealt with where it is read.
        if parts.peek().is_some()
            && (std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink())
                || path.join(".git").exists())
        {
            return true;
        }
    }
    false
}

/// The ones of `names` git ignores; `None` when it would not say.
fn ignored(root: &Path, names: &[String]) -> Option<HashSet<String>> {
    let mut child = vivianne_tools::proc::quiet_std("git")
        .args(["check-ignore", "-z", "--stdin"])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut input = names.join("\0").into_bytes();
    input.push(0);
    child.stdin.take()?.write_all(&input).ok()?;
    let out = child.wait_with_output().ok()?;
    // 0 is some are ignored and 1 is none are. Anything else is no answer.
    matches!(out.status.code(), Some(0 | 1)).then(|| {
        out.stdout
            .split(|b| *b == 0)
            .filter_map(|name| String::from_utf8(name.to_vec()).ok())
            .collect()
    })
}

/// The ones of `names` (within `root`, with `/` between folders) whose content may be read. `never` are folders
/// nothing is read from: the history itself and the person's Vivianne folder.
pub(super) fn readable(
    root: &Path,
    repository: bool,
    never: &[PathBuf],
    mut names: Vec<String>,
) -> Vec<String> {
    names.retain(|name| {
        let path = root.join(name);
        !name.split('/').any(|part| part == ".git")
            && !never.iter().any(|folder| path.starts_with(folder))
            && !leaves(root, name)
            && (repository
                || (!name.split('/').any(|part| SKIPPED.contains(&part))
                    && !name.rsplit('/').next().is_some_and(secret_name)))
    });
    if !repository {
        return names;
    }
    let mut kept = Vec::new();
    for chunk in names.chunks(ASKED) {
        match ignored(root, chunk) {
            Some(out) => kept.extend(chunk.iter().filter(|name| !out.contains(*name)).cloned()),
            None => vivianne_core::debuglog::log("edits", "git would not say what it ignores"),
        }
    }
    kept
}
