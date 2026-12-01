//! The history as it is read: moments, newest first. A moment is a message's changes in a thread, or a stretch of
//! changes made outside, each file once with where it started and where it ended.

use std::collections::BTreeMap;

use super::store::{Content, Entry, Origin, Source};

/// Changes with no thread that are closer together than this are one moment.
const SAME_STRETCH_MS: u64 = 10 * 60 * 1000;

/// One file within a moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub path: String,
    /// How sure it is who changed this file, the least sure of its changes.
    pub source: Source,
    pub(super) before: Content,
    pub(super) after: Content,
}

/// What happened to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Added,
    Deleted,
    Modified,
}

impl Changed {
    #[must_use]
    pub fn kind(&self) -> Kind {
        match (&self.before, &self.after) {
            (Content::Absent, _) => Kind::Added,
            (_, Content::Absent) => Kind::Deleted,
            _ => Kind::Modified,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    /// Its first entry's number: the same however much is added to it.
    pub id: u64,
    pub source: Source,
    pub origin: Origin,
    /// When its newest change was recorded.
    pub at_ms: u64,
    /// By path.
    pub files: Vec<Changed>,
}

/// Whether `entry` belongs with the moment being gathered, which was last added to at `at_ms`.
fn together(source: Source, origin: &Origin, at_ms: u64, entry: &Entry) -> bool {
    match (&origin.thread, &entry.origin.thread) {
        (Some(ours), Some(theirs)) => ours == theirs && origin.turn == entry.origin.turn,
        (None, None) => {
            source == entry.source && entry.at_ms.saturating_sub(at_ms) <= SAME_STRETCH_MS
        }
        _ => false,
    }
}

/// `entries`, oldest first as the history gives them, as moments, newest first.
pub(super) fn moments(entries: &[Entry]) -> Vec<Moment> {
    let mut gathered: Vec<(Moment, BTreeMap<String, Changed>)> = Vec::new();
    for entry in entries {
        let joins = gathered
            .last()
            .is_some_and(|(m, _)| together(m.source, &m.origin, m.at_ms, entry));
        if !joins {
            let moment = Moment {
                id: entry.seq,
                source: entry.source,
                origin: entry.origin.clone(),
                at_ms: entry.at_ms,
                files: Vec::new(),
            };
            gathered.push((moment, BTreeMap::new()));
        }
        if let Some((moment, files)) = gathered.last_mut() {
            moment.at_ms = entry.at_ms;
            moment.source = least_sure(moment.source, entry.source);
            files
                .entry(entry.path.clone())
                .and_modify(|file| {
                    file.after = entry.after.clone();
                    file.source = least_sure(file.source, entry.source);
                })
                .or_insert_with(|| Changed {
                    path: entry.path.clone(),
                    source: entry.source,
                    before: entry.before.clone(),
                    after: entry.after.clone(),
                });
        }
    }
    gathered
        .into_iter()
        .rev()
        .filter_map(|(mut moment, files)| {
            // Changed and changed back within the moment: nothing to show.
            moment.files = files
                .into_values()
                .filter(|file| !file.before.same_as(&file.after))
                .collect();
            (!moment.files.is_empty()).then_some(moment)
        })
        .collect()
}

/// Within a thread's moment, a change found afterwards is less sure than one a tool was seen to make.
fn least_sure(so_far: Source, next: Source) -> Source {
    if next == Source::Run && so_far == Source::Tool {
        Source::Run
    } else {
        so_far
    }
}

/// A unified diff of one file between two texts, as a diff view reads it. `None` is no file on that side.
pub(super) fn patch(path: &str, before: Option<&str>, after: Option<&str>) -> String {
    let old = before.map_or_else(|| "/dev/null".to_owned(), |_| format!("a/{path}"));
    let new = after.map_or_else(|| "/dev/null".to_owned(), |_| format!("b/{path}"));
    let body = similar::TextDiff::from_lines(before.unwrap_or(""), after.unwrap_or(""))
        .unified_diff()
        .context_radius(3)
        .header(&old, &new)
        .to_string();
    if body.is_empty() {
        return body;
    }
    format!("diff --git a/{path} b/{path}\n{body}")
}

#[cfg(test)]
#[path = "timeline_tests.rs"]
mod tests;
