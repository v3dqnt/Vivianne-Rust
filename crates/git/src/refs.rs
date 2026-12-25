//! Branches and tags: the list a person picks from, what contains a commit, and whether anything has moved.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use tokio_util::sync::CancellationToken;

use crate::log::{Ref, named};
use crate::run::{Answer, GitError, Limits, is_oid, read};

const LIMITS: Limits = Limits {
    time: Duration::from_secs(20),
    bytes: 32 * 1024 * 1024,
};

/// The most branches and tags offered in a list, the ones used last first.
const LISTED: usize = 500;

/// One branch or tag to pick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listed {
    /// The whole name, for [`crate::Scope::Ref`].
    pub full: String,
    #[serde(flatten)]
    pub named: Ref,
}

/// Everything branches and tags said at one look: equal when nothing moved.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Standing {
    refs: Vec<u8>,
    head: Vec<u8>,
}

impl Standing {
    /// The branches and tags to pick from.
    #[must_use]
    pub fn listed(&self) -> Vec<Listed> {
        String::from_utf8_lossy(&self.refs)
            .lines()
            .filter_map(|line| line.split_once(' '))
            .filter_map(|(_, full)| {
                named(full).map(|named| Listed {
                    full: full.to_owned(),
                    named,
                })
            })
            .take(LISTED)
            .collect()
    }
}

fn whole(answer: Answer) -> Result<Vec<u8>, GitError> {
    if answer.cut {
        return Err(GitError::TooLarge);
    }
    Ok(answer.bytes)
}

/// Where the repository keeps its `HEAD`.
pub async fn git_dir(root: &Path, stop: &CancellationToken) -> Result<PathBuf, GitError> {
    let said = whole(read(root, ["rev-parse", "--absolute-git-dir"], LIMITS, stop).await?)?;
    Ok(PathBuf::from(
        String::from_utf8_lossy(&said).trim_end_matches(['\r', '\n']),
    ))
}

/// One look at every branch, tag and what is checked out: one process and one small file.
pub async fn standing(
    root: &Path,
    git_dir: &Path,
    stop: &CancellationToken,
) -> Result<Standing, GitError> {
    let args = [
        "for-each-ref",
        "--sort=-creatordate",
        "--format=%(objectname) %(refname)",
        "refs/heads",
        "refs/remotes",
        "refs/tags",
    ];
    let refs = whole(read(root, args, LIMITS, stop).await?)?;
    // Which branch is checked out is a line in a file; asking git for it would be another process.
    let head = tokio::task::spawn_blocking({
        let path = git_dir.join("HEAD");
        move || {
            use std::io::Read as _;
            let mut head = Vec::new();
            std::fs::File::open(path)
                .and_then(|file| file.take(4096).read_to_end(&mut head))
                .map(|_| head)
        }
    })
    .await
    .ok()
    .and_then(Result::ok)
    .unwrap_or_default();
    Ok(Standing { refs, head })
}

/// The branches and tags a commit is in.
pub async fn containing(
    root: &Path,
    oid: &str,
    stop: &CancellationToken,
) -> Result<Vec<Ref>, GitError> {
    if !is_oid(oid) {
        return Err(GitError::NotACommit);
    }
    let args = [
        "for-each-ref".to_owned(),
        format!("--contains={oid}"),
        "--format=%(refname)".to_owned(),
        "refs/heads".to_owned(),
        "refs/remotes".to_owned(),
        "refs/tags".to_owned(),
    ];
    let said = whole(read(root, args, LIMITS, stop).await?)?;
    let mut found: Vec<Ref> = String::from_utf8_lossy(&said)
        .lines()
        .filter_map(named)
        .collect();
    found.sort();
    Ok(found)
}
