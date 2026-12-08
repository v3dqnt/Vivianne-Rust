//! Undoing a moment: putting a file back as it was before that moment changed it. Only files are touched, never git,
//! and a file that changed since the moment, or whose old content is not kept, is refused and left alone.

use std::fmt;

use super::record::Recording;
use super::store::Content;
use super::timeline::{Changed, Moment};

/// What an undo did to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Did {
    /// The content from before the moment is back.
    Restored,
    /// The moment created the file, so it was deleted.
    Removed,
    /// The moment deleted the file, so it was made again.
    Recreated,
}

/// A file that was undone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undone {
    pub path: String,
    pub did: Did,
}

/// Why a file was not undone. Nothing was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoRefused {
    /// No history can be kept for this folder.
    NoHistory,
    /// The path is not inside the project, or is a link.
    OutsideProject,
    /// The file is not as the moment left it: it was changed afterwards.
    ChangedSince,
    /// What the file held before is binary or too large, so it was never kept.
    NotKept,
    /// What the file held before was dropped to keep the history within its size.
    Gone,
    /// The file could not be read or written.
    Failed(String),
}

impl fmt::Display for UndoRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoHistory => "No edit history can be kept for this folder.",
            Self::OutsideProject => "The file is outside the project folder, or is a link.",
            Self::ChangedSince => {
                "The file changed after this moment, so undoing it would lose that."
            }
            Self::NotKept => {
                "What the file held before is binary or too large, so it was not kept."
            }
            Self::Gone => "What the file held before was dropped to keep the history small.",
            Self::Failed(why) => return write!(f, "The file could not be restored: {why}"),
        })
    }
}

fn failed(error: impl fmt::Display) -> UndoRefused {
    UndoRefused::Failed(error.to_string())
}

impl Recording {
    /// Puts one file of a moment back as it was before that moment: restores its old content, deletes it when the
    /// moment created it, makes it again when the moment deleted it. The undo is recorded as a change made outside
    /// any thread, so the timeline shows it. Blocks.
    ///
    /// # Errors
    /// See [`UndoRefused`]; nothing is written then.
    pub fn undo(&self, file: &Changed) -> Result<Undone, UndoRefused> {
        let (project, path, old) = self.prepare(file)?;
        let did = if let Some(bytes) = old {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder).map_err(failed)?;
            }
            vivianne_tools::files::guard::write_atomic_blocking(&path, &bytes).map_err(failed)?;
            if file.after == Content::Absent {
                Did::Recreated
            } else {
                Did::Restored
            }
        } else {
            std::fs::remove_file(&path).map_err(failed)?;
            Did::Removed
        };
        if let Err(error) = project.record_undo(&file.path, file.before.clone()) {
            // The file is already back; only the timeline misses it.
            vivianne_core::debuglog::log("edits", error.to_string());
        }
        Ok(Undone {
            path: file.path.clone(),
            did,
        })
    }

    /// What [`Self::undo`] would do to the file, with every check it makes and nothing written. Blocks.
    ///
    /// # Errors
    /// The same as [`Self::undo`] would give.
    pub fn check(&self, file: &Changed) -> Result<Did, UndoRefused> {
        let (_, _, old) = self.prepare(file)?;
        Ok(match (old, &file.after) {
            (Some(_), Content::Absent) => Did::Recreated,
            (Some(_), _) => Did::Restored,
            (None, _) => Did::Removed,
        })
    }

    /// The checks before a file is touched, and what is to be put back (`None` is to delete it).
    fn prepare(
        &self,
        file: &Changed,
    ) -> Result<
        (
            &super::project::Project,
            std::path::PathBuf,
            Option<Vec<u8>>,
        ),
        UndoRefused,
    > {
        let project = self.project().ok_or(UndoRefused::NoHistory)?;
        let path = project.root().join(&file.path);
        // Inside the project, not read through a link, and the same file the history names.
        let linked = std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink());
        if linked || project.name_of(&path).as_deref() != Some(file.path.as_str()) {
            return Err(UndoRefused::OutsideProject);
        }
        // What to put back must still be there.
        let old = match &file.before {
            Content::Absent => None,
            Content::Omitted { .. } => return Err(UndoRefused::NotKept),
            Content::Stored { .. } => Some(project.read(&file.before).ok_or(UndoRefused::Gone)?),
        };
        // The file must be as the moment left it.
        let now = match std::fs::symlink_metadata(&path) {
            Ok(found) if found.is_file() => project
                .keep(&std::fs::read(&path).map_err(failed)?)
                .map_err(failed)?,
            Ok(_) => return Err(UndoRefused::ChangedSince),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Content::Absent,
            Err(e) => return Err(failed(e)),
        };
        if !now.same_as(&file.after) {
            return Err(UndoRefused::ChangedSince);
        }
        Ok((project, path, old))
    }

    /// [`Self::undo`] for every file of a moment, each with its own answer: one that is refused does not stop the
    /// others. Blocks.
    #[must_use]
    pub fn undo_moment(&self, moment: &Moment) -> Vec<(String, Result<Undone, UndoRefused>)> {
        moment
            .files
            .iter()
            .map(|file| (file.path.clone(), self.undo(file)))
            .collect()
    }
}

#[cfg(test)]
#[path = "undo_tests.rs"]
mod tests;
