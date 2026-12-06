//! One file's diff, whichever list it was picked from, or the words that say why there is none.

use vivianne_runtime::edits::{Changed, NoDiff, Recording};
use vivianne_tools::git;

/// Which file was picked.
#[derive(Debug, Clone)]
pub enum Pick {
    /// A file of one of the agent's moments.
    Moment(Changed),
    /// A file of a commit (a merge: against its first parent).
    Commit { hash: String, path: String },
    /// The part of a working-tree file that is not yet committed; the staged part only when that is all there is.
    Work { path: String, staged: bool },
}

fn why(no: NoDiff) -> &'static str {
    match no {
        NoDiff::NotKept => "This file is binary or too large to keep.",
        NoDiff::Gone => "This content is no longer kept.",
        NoDiff::NoHistory => "The change could not be read.",
    }
}

/// What an empty patch means.
#[must_use]
pub fn nothing_to_draw(pick: &Pick) -> &'static str {
    if matches!(pick, Pick::Moment(_)) {
        "Only line endings or an empty file changed."
    } else {
        "No text diff to show: a binary file, or only line endings changed."
    }
}

/// The unified diff of the picked file.
///
/// # Errors
/// Why there is none, in words.
pub async fn read(recording: Recording, root: String, pick: Pick) -> Result<String, String> {
    match pick {
        Pick::Moment(file) => tokio::task::spawn_blocking(move || {
            recording.diff(&file).map_err(|no| why(no).to_owned())
        })
        .await
        .unwrap_or_else(|_| Err(why(NoDiff::NoHistory).to_owned())),
        Pick::Commit { hash, path } => Ok(git::commits::commit_patch(&root, &hash, &path).await),
        Pick::Work { path, staged } => Ok(git::diff_file(&root, &path, staged, None, false).await),
    }
}
