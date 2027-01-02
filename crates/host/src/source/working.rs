//! The Changes page's review before a commit: the reviewer chosen in Settings reads the uncommitted files, all or
//! the ticked ones. It is the pull request review's own code (`vivianne_runtime::review`), pointed at the working tree.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use vivianne_runtime::review::scan::Scan;
use vivianne_runtime::review::{local, store};

use super::review::{Found, found};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pane {
    pub reviewer_chosen: bool,
    pub running: bool,
    pub found: Option<Found>,
    /// Files whose diff changed since the reviewer read them, so their findings are out of date.
    pub out_of_date: Vec<String>,
    /// Files that were read, by path.
    pub files: Vec<String>,
    /// Each read file's diff fingerprint as the reviewer saw it, for the page to hold against the files as they are.
    pub reviewed: BTreeMap<String, String>,
}

/// What the review of the folder's uncommitted changes shows, against the files as they are now.
///
/// # Errors
/// The folder is not a git repository.
pub async fn pane(root: &str) -> Result<Pane, String> {
    let folder = PathBuf::from(root);
    let marks = local::marks(root).await?;
    let held = folder.clone();
    let (reviewer_chosen, result) = tokio::task::spawn_blocking(move || {
        (
            store::settings(&held).reviewer.is_some(),
            local::review(&held),
        )
    })
    .await
    .map_err(|error| error.to_string())?;
    Ok(Pane {
        reviewer_chosen,
        running: local::running(&folder),
        out_of_date: result
            .as_ref()
            .map_or_else(Vec::new, |r| local::out_of_date(r, &marks)),
        files: result
            .as_ref()
            .map_or_else(Vec::new, |r| r.files.keys().cloned().collect()),
        reviewed: result
            .as_ref()
            .map_or_else(BTreeMap::new, |r| r.files.clone()),
        found: result.map(|r| found(&r, "")),
    })
}

/// Starts the review of `files` (all when empty), charged to `thread` when one is given.
///
/// # Errors
/// As `vivianne_runtime::review::local::start`.
pub async fn start(root: &str, files: Vec<String>, thread: Option<String>) -> Result<(), String> {
    local::start(Path::new(root), files, thread).await
}

pub fn stop(root: &str) {
    let _ = local::stop(Path::new(root));
}

/// What the page needs to know of the changes as they are: a fingerprint of each file's diff, and what should not be
/// committed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Inspect {
    pub marks: BTreeMap<String, String>,
    pub scan: Scan,
}

/// # Errors
/// The folder is not a git repository.
pub async fn inspect(root: &str) -> Result<Inspect, String> {
    let all = local::changes(root).await?;
    let text: String = all.iter().map(|(_, t)| t.as_str()).collect();
    Ok(Inspect {
        marks: all
            .iter()
            .map(|(path, text)| (path.clone(), local::fingerprint(text)))
            .collect(),
        scan: vivianne_runtime::review::scan::scan(&text),
    })
}
