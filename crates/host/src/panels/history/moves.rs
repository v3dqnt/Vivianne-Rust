//! The moves on files of the working tree (stage, unstage, discard) and the commit.

use serde::Deserialize;
use vivianne_tools::git;
use vivianne_tools::git::worktree::{self, WorkFile};

use crate::text::plural;

/// What is done to files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Move {
    Stage,
    Unstage,
    Discard,
}

/// The paths a move names: a rename is two names, and a move on only one of them would leave the other behind.
#[must_use]
pub fn paths_of(files: &[&WorkFile]) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for file in files {
        for path in std::iter::once(&file.path).chain(file.old_path.as_ref()) {
            if !paths.contains(path) {
                paths.push(path.clone());
            }
        }
    }
    paths
}

/// What the question before a discard says is lost: new files are deleted from disk, the rest go back to the last
/// commit.
#[must_use]
pub fn discard_detail(files: &[&WorkFile]) -> String {
    let new = files
        .iter()
        .filter(|f| f.status == 'A' && f.old_path.is_none())
        .count();
    let rest = files.len() - new;
    let mut parts = Vec::new();
    if rest > 0 {
        parts.push(format!(
            "The changes to {} will be lost.",
            plural(rest as u64, "file", "files")
        ));
    }
    if new > 0 {
        parts.push(format!(
            "{} will be deleted from the disk.",
            plural(new as u64, "new file", "new files")
        ));
    }
    parts.push("This cannot be undone.".to_owned());
    parts.join(" ")
}

/// The question asked before changes are thrown away.
#[must_use]
pub fn discard_title(files: &[&WorkFile]) -> String {
    match files {
        [one] => format!("Discard the changes to {}?", one.path),
        many => format!(
            "Discard the changes to {}?",
            plural(many.len() as u64, "file", "files")
        ),
    }
}

/// # Errors
/// What git said.
pub async fn run(root: &str, kind: Move, paths: &[String]) -> Result<(), String> {
    match kind {
        Move::Stage => worktree::stage(root, paths).await,
        Move::Unstage => worktree::unstage(root, paths).await,
        Move::Discard => worktree::discard(root, paths).await,
    }
    .map(drop)
}

/// Commits what is staged when anything is, else everything.
///
/// # Errors
/// An empty message, or what git said.
pub async fn commit(root: &str, staged_only: bool, message: &str) -> Result<(), String> {
    if message.trim().is_empty() {
        return Err("Write a message first.".to_owned());
    }
    if staged_only {
        worktree::commit_staged(root, message.trim())
            .await
            .map(drop)
    } else {
        git::commit(root, message.trim(), None).await.map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, old: Option<&str>, status: char) -> WorkFile {
        WorkFile {
            path: path.to_owned(),
            old_path: old.map(str::to_owned),
            status,
            staged: false,
            unstaged: true,
            added: None,
            removed: None,
        }
    }

    #[test]
    fn a_rename_names_both_files_once() {
        let renamed = file("b.rs", Some("a.rs"), 'R');
        let plain = file("c.rs", None, 'M');
        let same = file("b.rs", None, 'M');
        assert_eq!(
            paths_of(&[&renamed, &plain, &same]),
            ["b.rs", "a.rs", "c.rs"]
        );
        assert!(paths_of(&[]).is_empty());
    }

    #[test]
    fn the_question_says_what_is_lost() {
        let new = file("n.rs", None, 'A');
        let edited = file("e.rs", None, 'M');
        let renamed = file("r.rs", Some("o.rs"), 'R');
        assert_eq!(
            discard_detail(&[&edited]),
            "The changes to 1 file will be lost. This cannot be undone."
        );
        assert_eq!(
            discard_detail(&[&new]),
            "1 new file will be deleted from the disk. This cannot be undone."
        );
        assert_eq!(
            discard_detail(&[&new, &edited, &renamed]),
            "The changes to 2 files will be lost. 1 new file will be deleted from the disk. This cannot be undone."
        );
    }
}
