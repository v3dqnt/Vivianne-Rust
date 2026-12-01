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
    pub before: Content,
    pub after: Content,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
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
#[must_use]
pub fn moments(entries: &[Entry]) -> Vec<Moment> {
    let mut gathered: Vec<(Source, Origin, u64, BTreeMap<String, (Content, Content)>)> = Vec::new();
    for entry in entries {
        let joins = gathered
            .last()
            .is_some_and(|(source, origin, at, _)| together(*source, origin, *at, entry));
        if !joins {
            gathered.push((
                entry.source,
                entry.origin.clone(),
                entry.at_ms,
                BTreeMap::new(),
            ));
        }
        if let Some((source, _, at, files)) = gathered.last_mut() {
            *at = entry.at_ms;
            // A thread's moment is as sure as its least sure change.
            if entry.source == Source::Run && *source == Source::Tool {
                *source = Source::Run;
            }
            files
                .entry(entry.path.clone())
                .and_modify(|(_, after)| *after = entry.after.clone())
                .or_insert_with(|| (entry.before.clone(), entry.after.clone()));
        }
    }
    gathered
        .into_iter()
        .rev()
        .filter_map(|(source, origin, at_ms, files)| {
            let files: Vec<Changed> = files
                .into_iter()
                // Changed and changed back within the moment: nothing to show.
                .filter(|(_, (before, after))| !before.same_as(after))
                .map(|(path, (before, after))| Changed {
                    path,
                    before,
                    after,
                })
                .collect();
            (!files.is_empty()).then_some(Moment {
                source,
                origin,
                at_ms,
                files,
            })
        })
        .collect()
}

/// A unified diff of one file between two texts, as a diff view reads it. `None` is no file on that side.
#[must_use]
pub fn patch(path: &str, before: Option<&str>, after: Option<&str>) -> String {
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
