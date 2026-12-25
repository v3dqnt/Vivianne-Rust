//! One commit: its whole message, the people, and the files it changed against its first parent or another.
//!
//! Ported from `GitHalo`'s `history.rs` (Apache-2.0, see `NOTICE`), changed: the message, the files and their line counts
//! come in one answer.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use tokio_util::sync::CancellationToken;

use crate::log::{plain, turns};
use crate::run::{Answer, GitError, Limits, is_oid, read};

const LIMITS: Limits = Limits {
    time: Duration::from_secs(30),
    bytes: 32 * 1024 * 1024,
};
/// The most files listed; the rest are counted.
const FILES: usize = 3000;
const BODY: usize = 64 * 1024;
const FORMAT: &str = "--format=%H%x00%P%x00%an%x00%ae%x00%at%x00%cn%x00%ct%x00%s%x00%b%x00";

/// Settings that would change what a diff looks like, or run something, put back to what the reader expects.
pub(crate) const STEADY: [&str; 8] = [
    "-c",
    "diff.suppressBlankEmpty=false",
    "-c",
    "log.showRoot=true",
    "-c",
    "log.follow=false",
    "-c",
    "core.quotePath=false",
];
pub(crate) const DIFF: [&str; 7] = [
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-relative",
    "--ignore-submodules=none",
    "--submodule=short",
    "--find-renames",
];
/// One commit by `log`, against its first parent.
pub(crate) const ONE: [&str; 6] = [
    "log",
    "--no-walk",
    "--no-show-signature",
    "--no-notes",
    "--no-decorate",
    "--diff-merges=first-parent",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangedFile {
    pub path: String,
    /// What it was called before, when it was renamed or copied.
    pub from: Option<String>,
    /// `A`, `M`, `D`, `R`, `C` or `T`.
    pub mark: char,
    /// None for a binary file.
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub oid: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub at: i64,
    /// Who made the commit from it, when that is someone else.
    pub committer: Option<String>,
    pub committed_at: i64,
    pub subject: String,
    pub body: String,
    pub files: Vec<ChangedFile>,
    /// All changed files, listed or not.
    pub count: usize,
}

fn broken() -> GitError {
    GitError::Said("Git's answer was cut short.".to_owned())
}

/// Reads `--raw --numstat -z`: every file's status, then every file's line counts, in the same order.
fn files(bytes: &[u8]) -> Result<Vec<ChangedFile>, GitError> {
    let mut parts = bytes
        .split(|b| *b == 0)
        .map(|part| part.strip_prefix(b"\n").unwrap_or(part))
        .filter(|part| !part.is_empty())
        .map(String::from_utf8_lossy);
    let mut found: Vec<ChangedFile> = Vec::new();
    let mut counted = 0;
    while let Some(part) = parts.next() {
        if part.starts_with(':') {
            let mark = part
                .rsplit(' ')
                .next()
                .and_then(|status| status.chars().next())
                .ok_or_else(broken)?;
            let first = parts.next().ok_or_else(broken)?.into_owned();
            let (path, from) = if matches!(mark, 'R' | 'C') {
                (parts.next().ok_or_else(broken)?.into_owned(), Some(first))
            } else {
                (first, None)
            };
            found.push(ChangedFile {
                path,
                from,
                mark,
                added: None,
                removed: None,
            });
            continue;
        }
        let mut counts = part.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) =
            (counts.next(), counts.next(), counts.next())
        else {
            return Err(broken());
        };
        // A renamed file's two names follow in parts of their own.
        if path.is_empty() {
            parts.next().ok_or_else(broken)?;
            parts.next().ok_or_else(broken)?;
        }
        if let Some(file) = found.get_mut(counted) {
            (file.added, file.removed) = (added.parse().ok(), removed.parse().ok());
        }
        counted += 1;
    }
    Ok(found)
}

fn whole(answer: Answer) -> Result<Vec<u8>, GitError> {
    if answer.cut {
        return Err(GitError::TooLarge);
    }
    Ok(answer.bytes)
}

fn args(parts: &[&[&str]], last: &[&str]) -> Vec<String> {
    parts
        .iter()
        .flat_map(|part| part.iter())
        .chain(last)
        .map(|arg| (*arg).to_owned())
        .collect()
}

/// Whether the stored commit names a parent. A shallow clone hides the parents it does not have, and a commit shown
/// against nothing would then look as if it had added every file.
async fn parent_missing(
    root: &Path,
    oid: &str,
    stop: &CancellationToken,
) -> Result<bool, GitError> {
    let stored = read(root, ["cat-file", "commit", oid], LIMITS, stop).await?;
    Ok(stored
        .bytes
        .split(|b| *b == b'\n')
        .take_while(|line| !line.is_empty())
        .any(|line| line.starts_with(b"parent ")))
}

/// Reads one commit. `against` is which of its parents to compare with, the first being 0.
pub async fn details(
    root: &Path,
    oid: &str,
    against: usize,
    stop: &CancellationToken,
) -> Result<Details, GitError> {
    if !is_oid(oid) {
        return Err(GitError::NotACommit);
    }
    let asked = args(
        &[&STEADY, &ONE, &DIFF],
        &["--raw", "--numstat", "-z", FORMAT, oid, "--"],
    );
    let bytes = whole(read(root, asked, LIMITS, stop).await?)?;
    let mut rest = bytes.as_slice();
    let mut next = || -> Result<String, GitError> {
        let end = rest.iter().position(|b| *b == 0).ok_or_else(broken)?;
        let field = String::from_utf8_lossy(&rest[..end]).into_owned();
        rest = &rest[end + 1..];
        Ok(field)
    };
    let (read_oid, parents) = (next()?, next()?);
    let (author, email, at) = (next()?, next()?, next()?);
    let (committer, committed_at) = (next()?, next()?);
    let (subject, body) = (next()?, next()?);
    let parents: Vec<String> = parents.split_whitespace().map(str::to_owned).collect();
    let mut changed = files(rest)?;
    if parents.is_empty() {
        if parent_missing(root, oid, stop).await? {
            return Err(GitError::Said(
                "This clone does not hold the commit before this one, so what changed can't be shown."
                    .to_owned(),
            ));
        }
    } else if against > 0 {
        let parent = parents.get(against).ok_or(GitError::NotACommit)?;
        let asked = args(
            &[&STEADY, &["diff-tree", "-r", "--no-commit-id"], &DIFF],
            &["--raw", "--numstat", "-z", parent, oid, "--"],
        );
        changed = files(&whole(read(root, asked, LIMITS, stop).await?)?)?;
    }
    let count = changed.len();
    changed.truncate(FILES);
    let body: String = body
        .trim()
        .chars()
        .filter(|c| (!c.is_control() || matches!(c, '\n' | '\t')) && !turns(*c))
        .take(BODY)
        .collect();
    let author = plain(&author, 200);
    let committer = plain(&committer, 200);
    Ok(Details {
        oid: read_oid,
        parents,
        committer: (committer != author).then_some(committer),
        author,
        email: plain(&email, 200),
        at: at.trim().parse().unwrap_or_default(),
        committed_at: committed_at.trim().parse().unwrap_or_default(),
        subject: plain(&subject, 2000),
        body,
        files: changed,
        count,
    })
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn counts_go_to_their_files_past_a_rename_and_a_binary() {
        let raw = b"\0\n:100644 100644 a b R090\0old.rs\0new.rs\0:100644 100644 a b M\0p.png\0:000000 100644 0 b A\0c.rs\x003\t1\t\0old.rs\0new.rs\0-\t-\tp.png\x007\t0\tc.rs\0";
        let read = files(raw).expect("files");
        let short: Vec<_> = read
            .iter()
            .map(|f| (f.path.as_str(), f.mark, f.added, f.removed))
            .collect();
        assert_eq!(
            short,
            [
                ("new.rs", 'R', Some(3), Some(1)),
                ("p.png", 'M', None, None),
                ("c.rs", 'A', Some(7), Some(0))
            ]
        );
        assert_eq!(read[0].from.as_deref(), Some("old.rs"));
        // Hostile or cut answers are refused or shorter, never a crash.
        for end in 0..raw.len() {
            let _ = files(&raw[..end]);
        }
    }
}
