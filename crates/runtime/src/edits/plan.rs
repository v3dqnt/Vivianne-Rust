//! Going back as a plan: what putting a thread's files back to before one of its turns would do, file by file, for the
//! person to look at and change before anything is written. Nothing here writes until `undo_paths_since` is called, and
//! that takes only the paths the person kept.

use std::collections::BTreeMap;

use super::read::NoDiff;
use super::record::Recording;
use super::store::Content;
use super::timeline::{Changed, Kind, Moment};
use super::undo::UndoRefused;

/// What putting one file back would do, over all the thread's changes to it since the turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub path: String,
    /// Added: the thread created it, so it would be deleted. Deleted: it would be made again. Modified: restored.
    pub kind: Kind,
    /// How many moments of the thread touched it since.
    pub changes: usize,
    /// Lines the file has now, and lines it would have after.
    pub lines_now: usize,
    pub lines_back: usize,
    /// Why it cannot be put back, when it cannot. It is shown and left unticked, never silently skipped.
    pub blocked: Option<UndoRefused>,
}

/// How putting one file back went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub path: String,
    pub result: Result<(), UndoRefused>,
}

/// The thread's changes from `turn` on, oldest first, by path.
/// The thread's moments in the order they were recorded, from where its turn numbers last started again. A turn is
/// numbered by how many messages the person typed, and compacting or rewinding a thread drops some, so the numbers
/// restart lower; moments numbered before that would otherwise pass for newer turns.
fn current_numbering<'a>(moments: &'a [Moment], thread: &str) -> Vec<&'a Moment> {
    let mut mine: Vec<&Moment> = moments
        .iter()
        .filter(|m| m.origin.thread.as_deref() == Some(thread) && m.origin.turn.is_some())
        .collect();
    mine.sort_by_key(|m| m.id);
    let restart = mine
        .windows(2)
        .rposition(|w| w[1].origin.turn < w[0].origin.turn)
        .map_or(0, |i| i + 1);
    mine.split_off(restart)
}

/// The thread's moments from turn `turn` on, in the numbering it uses now.
#[must_use]
pub fn of_turn_on<'a>(moments: &'a [Moment], thread: &str, turn: u64) -> Vec<&'a Moment> {
    current_numbering(moments, thread)
        .into_iter()
        .filter(|m| m.origin.turn.is_some_and(|t| t >= turn))
        .collect()
}

fn by_path(moments: &[Moment], thread: &str, turn: u64) -> BTreeMap<String, Vec<Changed>> {
    let mut mine = of_turn_on(moments, thread, turn);
    mine.sort_by_key(|m| m.at_ms);
    let mut found: BTreeMap<String, Vec<Changed>> = BTreeMap::new();
    for moment in mine {
        for file in &moment.files {
            found
                .entry(file.path.clone())
                .or_default()
                .push(file.clone());
        }
    }
    found
}

#[allow(clippy::naive_bytecount)]
fn lines(recording: &Recording, content: &Content) -> usize {
    match content {
        Content::Stored { .. } => recording
            .project()
            .and_then(|p| p.read(content))
            .map_or(0, |bytes| bytes.iter().filter(|b| **b == b'\n').count() + 1),
        _ => 0,
    }
}

/// The file as one change: from what it was before the first of them to what it was after the last.
fn net(changes: &[Changed]) -> Option<Changed> {
    let (first, last) = (changes.first()?, changes.last()?);
    Some(Changed {
        path: first.path.clone(),
        source: last.source,
        before: first.before.clone(),
        after: last.after.clone(),
    })
}

impl Recording {
    /// The turn of this thread's newest recorded change, which is the newest run.
    ///
    /// # Errors
    /// No history can be kept for the folder.
    pub fn newest_turn(&self, thread: &str) -> Result<Option<u64>, String> {
        let timeline = self.moments_since(None, 1_000)?;
        Ok(timeline.and_then(|t| {
            current_numbering(&t.moments, thread)
                .last()
                .and_then(|m| m.origin.turn)
        }))
    }

    /// Each file the thread changed from `turn` on, with what putting it back would do and whether it can be. A file
    /// the thread changed and then put back by hand has nothing to undo and is left out. Blocks.
    ///
    /// # Errors
    /// No history can be kept for the folder.
    #[allow(clippy::expect_used)]
    pub fn plan_since(&self, thread: &str, turn: u64) -> Result<Vec<Planned>, String> {
        let Some(timeline) = self.moments_since(None, 1_000)? else {
            return Ok(Vec::new());
        };
        let mut plan = Vec::new();
        for (path, changes) in by_path(&timeline.moments, thread, turn) {
            let Some(whole) = net(&changes) else { continue };
            if whole.before.same_as(&whole.after) {
                continue;
            }
            // The newest change must still be what is on disk; the older ones then follow in order.
            let newest = changes.last().expect("a path has a change");
            let blocked = self.check(newest).err().or_else(|| match &whole.before {
                Content::Omitted { .. } => Some(UndoRefused::NotKept),
                Content::Stored { .. }
                    if self.project().and_then(|p| p.read(&whole.before)).is_none() =>
                {
                    Some(UndoRefused::Gone)
                }
                _ => None,
            });
            plan.push(Planned {
                kind: whole.kind(),
                changes: changes.len(),
                lines_now: lines(self, &whole.after),
                lines_back: lines(self, &whole.before),
                blocked,
                path,
            });
        }
        Ok(plan)
    }

    /// The unified diff of what putting `path` back would change: its content now against what it would hold. Blocks.
    ///
    /// # Errors
    /// See [`NoDiff`]; also when the thread did not change the file.
    pub fn diff_since(&self, thread: &str, turn: u64, path: &str) -> Result<String, NoDiff> {
        let timeline = self
            .moments_since(None, 1_000)
            .ok()
            .flatten()
            .ok_or(NoDiff::NoHistory)?;
        let all = by_path(&timeline.moments, thread, turn);
        let whole = all.get(path).and_then(|c| net(c)).ok_or(NoDiff::Gone)?;
        // Shown as the change the thread made; what undoing does is its reverse.
        self.diff(&whole)
    }

    /// Puts back the named files only, each from its newest change to its oldest, stopping at a file's first refusal
    /// and going on with the next file. A path the thread did not change is refused. Blocks.
    #[must_use]
    pub fn undo_paths_since(&self, thread: &str, turn: u64, paths: &[String]) -> Vec<Step> {
        let Ok(Some(timeline)) = self.moments_since(None, 1_000) else {
            return paths
                .iter()
                .map(|p| Step {
                    path: p.clone(),
                    result: Err(UndoRefused::NoHistory),
                })
                .collect();
        };
        let all = by_path(&timeline.moments, thread, turn);
        paths
            .iter()
            .map(|path| {
                let result = match all.get(path) {
                    None => Err(UndoRefused::ChangedSince),
                    Some(changes) => changes
                        .iter()
                        .rev()
                        .try_for_each(|c| self.undo(c).map(|_| ())),
                };
                Step {
                    path: path.clone(),
                    result,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edits::{Origin, Source};

    fn moment(id: u64, thread: &str, turn: u64) -> Moment {
        Moment {
            id,
            source: Source::Tool,
            origin: Origin {
                thread: Some(thread.to_owned()),
                turn: Some(turn),
                prompt: None,
            },
            at_ms: id,
            files: Vec::new(),
        }
    }

    fn ids(found: &[&Moment]) -> Vec<u64> {
        found.iter().map(|m| m.id).collect()
    }

    #[test]
    fn after_compaction_lower_turn_numbers_are_the_newest_runs() {
        // Turns 5 and 6, then the thread was compacted and its next turn counted as 3.
        let moments = [
            moment(1, "t", 5),
            moment(2, "t", 6),
            moment(3, "t", 3),
            moment(4, "o", 9),
        ];
        assert_eq!(ids(&of_turn_on(&moments, "t", 3)), [3]);
        assert_eq!(ids(&of_turn_on(&moments, "t", 1)), [3]);
        assert_eq!(
            current_numbering(&moments, "t")
                .last()
                .and_then(|m| m.origin.turn),
            Some(3)
        );
    }

    #[test]
    fn without_a_restart_every_turn_from_the_one_picked_is_kept() {
        let moments = [
            moment(1, "t", 1),
            moment(2, "t", 2),
            moment(3, "t", 2),
            moment(4, "t", 4),
        ];
        assert_eq!(ids(&of_turn_on(&moments, "t", 2)), [2, 3, 4]);
    }
}
