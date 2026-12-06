//! What a page or a sync asks of the history: its moments when there is something new, and one file's diff. How the
//! history is kept stays behind this.

use super::project::Project;
use super::record::Recording;
use super::store::{Content, Error};
use super::timeline::{Changed, Moment, moments, patch};

/// The history as it was at one look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    /// Newest first.
    pub moments: Vec<Moment>,
    /// Give this back to [`Recording::moments_since`] to hear only of what is newer.
    pub upto: u64,
}

/// Why a change has no diff to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoDiff {
    /// Binary or too large to have been kept.
    NotKept,
    /// Dropped to keep the history within its size.
    Gone,
    NoHistory,
}

/// The text of one side; `None` is no file.
fn side(project: &Project, content: &Content) -> Result<Option<String>, NoDiff> {
    match content {
        Content::Absent => Ok(None),
        Content::Omitted { .. } => Err(NoDiff::NotKept),
        Content::Stored { .. } => project
            .read(content)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .map(Some)
            .ok_or(NoDiff::Gone),
    }
}

impl Recording {
    /// The newest `most` moments, or `None` when nothing was recorded after `upto`. A moment still being added to
    /// comes again under the same id. Blocks.
    ///
    /// # Errors
    /// What to tell the person when there is no history to read.
    pub fn moments_since(
        &self,
        upto: Option<u64>,
        most: usize,
    ) -> Result<Option<Timeline>, String> {
        let project = self
            .project()
            .ok_or("No edit history can be kept for this folder.")?;
        let said = |error: Error| error.to_string();
        let newest = project.newest().map_err(said)?;
        if upto == Some(newest) {
            return Ok(None);
        }
        let mut found = project.with_entries(moments).map_err(said)?;
        found.truncate(most);
        Ok(Some(Timeline {
            moments: found,
            upto: newest,
        }))
    }

    /// The unified diff of one file within a moment; empty when only line ends differ. Blocks.
    ///
    /// # Errors
    /// See [`NoDiff`].
    pub fn diff(&self, changed: &Changed) -> Result<String, NoDiff> {
        let project = self.project().ok_or(NoDiff::NoHistory)?;
        let before = side(project, &changed.before)?;
        let after = side(project, &changed.after)?;
        Ok(patch(&changed.path, before.as_deref(), after.as_deref()))
    }
}
