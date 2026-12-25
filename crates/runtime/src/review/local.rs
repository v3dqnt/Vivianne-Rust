//! A review of the folder's uncommitted changes, before they are committed. It is the pull request review's own
//! reviewer, answer reader and store; only where the diff comes from differs, and that it asks nothing of GitHub.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use vivianne_tools::git::git;

use super::prompt::{self, Cut, Pull};
use super::scan::{self, Scan};
use super::{PullRef, Review, run, store};

/// New files read at most: a build folder that was not ignored must not stall the page.
const MOST_NEW: usize = 200;
/// A new file larger than this is not read.
const MOST_NEW_BYTES: u64 = 200_000;

/// What stands for the folder in the reviews' store.
#[must_use]
pub fn pull_ref(folder: &Path) -> PullRef {
    PullRef {
        repo: format!(
            "{}{}",
            store::LOCAL,
            folder
                .display()
                .to_string()
                .replace('\\', "/")
                .to_lowercase()
        ),
        number: 0,
    }
}

/// A short, steady fingerprint of some text (FNV-1a): the same text gives the same one in every run.
#[must_use]
pub fn fingerprint(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// A new file as a diff that adds all of it. A file that cannot be read as text is written as a binary one.
fn addition(path: &str, content: Option<&str>) -> String {
    match content {
        Some(text) => {
            let count = text.lines().count();
            let mut body = String::new();
            for line in text.lines() {
                let _ = writeln!(body, "+{line}");
            }
            format!(
                "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{count} @@\n{body}"
            )
        }
        None => format!(
            "diff --git a/{path} b/{path}\nnew file mode 100644\nBinary files /dev/null and b/{path} differ\n"
        ),
    }
}

/// Every changed file of the folder, tracked or new, as its path and its diff. A new file whose name says it holds
/// secrets is never read.
///
/// # Errors
/// The folder is not a git repository.
pub async fn changes(root: &str) -> Result<Vec<(String, String)>, String> {
    let tracked = if let Ok(text) = git(root, &["diff", "HEAD", "--no-renames"]).await {
        text
    } else {
        // A repository with no commit yet: what is staged and what is not.
        let staged = git(root, &["diff", "--cached", "--no-renames"]).await?;
        let rest = git(root, &["diff", "--no-renames"])
            .await
            .unwrap_or_default();
        format!("{staged}\n{rest}")
    };
    let mut files = prompt::sections(&tracked);
    let top = git(root, &["rev-parse", "--show-toplevel"])
        .await
        .map_or_else(|_| root.to_owned(), |t| t.trim().to_owned());
    let others = git(
        root,
        &[
            "ls-files",
            "-z",
            "--others",
            "--exclude-standard",
            "--full-name",
        ],
    )
    .await
    .unwrap_or_default();
    let names: Vec<String> = others
        .split('\0')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .take(MOST_NEW)
        .map(str::to_owned)
        .collect();
    let added = tokio::task::spawn_blocking(move || {
        names
            .into_iter()
            .map(|name| {
                let path = Path::new(&top).join(&name);
                let text = (!prompt::withheld(&name))
                    .then(|| std::fs::symlink_metadata(&path).ok())
                    .flatten()
                    .filter(|m| m.is_file() && m.len() <= MOST_NEW_BYTES)
                    .and_then(|_| std::fs::read_to_string(&path).ok());
                let section = addition(&name, text.as_deref());
                (name, section)
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| e.to_string())?;
    files.extend(added);
    Ok(files)
}

/// The fingerprint of each changed file's diff.
///
/// # Errors
/// As [`changes`].
pub async fn marks(root: &str) -> Result<BTreeMap<String, String>, String> {
    Ok(changes(root)
        .await?
        .into_iter()
        .map(|(path, text)| (path, fingerprint(&text)))
        .collect())
}

/// What debugging and secret-shaped lines the uncommitted changes hold (never their text).
///
/// # Errors
/// As [`changes`].
pub async fn scan(root: &str) -> Result<Scan, String> {
    let all: String = changes(root).await?.into_iter().map(|(_, t)| t).collect();
    Ok(scan::scan(&all))
}

/// What a review of `only` (the whole change when empty) is asked, and the files it was shown.
pub(super) async fn prepare(
    folder: &Path,
    only: &[String],
) -> Result<(Pull, Cut, BTreeMap<String, String>), String> {
    let all = changes(&folder.display().to_string()).await?;
    if all.is_empty() {
        return Err("There is nothing uncommitted to review.".to_owned());
    }
    let chosen: Vec<(String, String)> = all
        .into_iter()
        .filter(|(path, _)| only.is_empty() || only.contains(path))
        .collect();
    if chosen.is_empty() {
        return Err("None of the chosen files has changes.".to_owned());
    }
    let diff: String = chosen.iter().map(|(_, text)| text.as_str()).collect();
    let cut = prompt::cut(&diff);
    if cut.diff.is_empty() {
        return Err("There is no text change to read.".to_owned());
    }
    let marks = chosen
        .iter()
        .filter(|(path, _)| !cut.left_out.contains(path))
        .map(|(path, text)| (path.clone(), fingerprint(text)))
        .collect();
    let pull = Pull {
        title: "Uncommitted changes".to_owned(),
        local: true,
        ..Pull::default()
    };
    Ok((pull, cut, marks))
}

/// Starts a review of `files` (all of them when empty). `opened_in` is the thread it is charged to; none makes a new one.
///
/// # Errors
/// No reviewer is chosen, one is under way, or there is nothing to read.
pub async fn start(
    folder: &Path,
    files: Vec<String>,
    opened_in: Option<String>,
) -> Result<(), String> {
    run::start_with(
        run::Request {
            folder: folder.to_path_buf(),
            pull: pull_ref(folder),
            opened_in,
            author: None,
        },
        Some(files),
    )
    .await
}

/// Stops the review of the folder, if one is under way.
#[must_use]
pub fn stop(folder: &Path) -> bool {
    run::stop(&pull_ref(folder))
}

#[must_use]
pub fn running(folder: &Path) -> bool {
    run::running(&pull_ref(folder))
}

/// The last finished review of the folder's uncommitted changes.
#[must_use]
pub fn review(folder: &Path) -> Option<Review> {
    store::review(&pull_ref(folder))
}

/// The files of `review` whose diff is no longer what the reviewer saw: edited since, or no longer changed.
#[must_use]
pub fn out_of_date(review: &Review, now: &BTreeMap<String, String>) -> Vec<String> {
    review
        .files
        .iter()
        .filter(|(path, mark)| now.get(*path) != Some(*mark))
        .map(|(path, _)| path.clone())
        .collect()
}

#[cfg(test)]
#[path = "local_tests.rs"]
mod tests;
