//! One file's diff in a commit.
//!
//! The exact matching of a path and the size limits are ported from `GitHalo`'s `history.rs` (Apache-2.0, see `NOTICE`),
//! changed.

use std::path::{Component, Path};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::details::{DIFF, ONE, STEADY};
use crate::run::{GitError, Limits, is_oid, read};

const TIME: Duration = Duration::from_secs(30);
const HUNKS: usize = 512 * 1024;
const WHOLE_FILE: usize = 1024 * 1024;

/// Which file of which commit, and how to show it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PatchAsk {
    pub oid: String,
    pub path: String,
    /// What it was called before, when it was renamed.
    pub from: Option<String>,
    /// The parent to compare with; none for the first.
    pub parent: Option<String>,
    /// The whole file round the changes.
    pub whole: bool,
    /// Leaves out changes of spaces only.
    pub ignore_space: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Patch {
    pub text: String,
    /// The diff goes on past what is shown.
    pub cut: bool,
}

/// A path that matches this file and nothing else. A plain path also matches everything under a folder of that name,
/// which a commit that turned a file into a folder has. In a glob from the top, with the first letter of the name
/// escaped, only the file is left.
fn exactly(path: &str) -> Result<String, GitError> {
    let refused = || GitError::Said("That is not a file of the repository.".to_owned());
    let mut spec = ":(top,glob)".to_owned();
    let mut parts = Path::new(path).components().peekable();
    if parts.peek().is_none() {
        return Err(refused());
    }
    while let Some(part) = parts.next() {
        let Component::Normal(name) = part else {
            return Err(refused());
        };
        let last = parts.peek().is_none();
        for (at, c) in name.to_str().ok_or_else(refused)?.chars().enumerate() {
            if (last && at == 0) || matches!(c, '*' | '?' | '[' | '\\') {
                spec.push('\\');
            }
            spec.push(c);
        }
        if !last {
            spec.push('/');
        }
    }
    Ok(spec)
}

/// Reads the diff. One that is too long ends at a whole line, and says so.
pub async fn patch(
    root: &Path,
    ask: &PatchAsk,
    stop: &CancellationToken,
) -> Result<Patch, GitError> {
    if !is_oid(&ask.oid) || ask.parent.as_deref().is_some_and(|parent| !is_oid(parent)) {
        return Err(GitError::NotACommit);
    }
    let mut args: Vec<String> = STEADY.map(str::to_owned).to_vec();
    if ask.parent.is_some() {
        args.extend(["diff-tree", "-r", "--no-commit-id"].map(str::to_owned));
    } else {
        args.extend(ONE.map(str::to_owned));
        args.push("--format=".to_owned());
    }
    args.extend(DIFF.map(str::to_owned));
    args.extend(["--patch", "--src-prefix=a/", "--dst-prefix=b/"].map(str::to_owned));
    if ask.whole {
        args.push("--unified=1000000".to_owned());
    }
    if ask.ignore_space {
        args.push("--ignore-all-space".to_owned());
    }
    args.extend(ask.parent.clone());
    args.push(ask.oid.clone());
    args.push("--".to_owned());
    for path in ask.from.iter().chain([&ask.path]) {
        args.push(exactly(path)?);
    }
    let limits = Limits {
        time: TIME,
        bytes: if ask.whole { WHOLE_FILE } else { HUNKS },
    };
    let answer = read(root, args, limits, stop).await?;
    let mut bytes = answer.bytes;
    if answer.cut
        && let Some(end) = bytes.iter().rposition(|b| *b == b'\n')
    {
        bytes.truncate(end + 1);
    }
    Ok(Patch {
        text: String::from_utf8_lossy(&bytes)
            .trim_start_matches('\n')
            .to_owned(),
        cut: answer.cut,
    })
}
