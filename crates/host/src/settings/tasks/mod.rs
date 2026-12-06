//! Scheduled tasks: listing and searching them, pausing, running now, deleting and clearing the ended.

pub mod form;

use serde::Serialize;
use vivianne_runtime::schedule::board::{self, State};
use vivianne_runtime::schedule::store::{Entry, MAX_PAGE, Patch, Store, StoreError};

#[must_use]
pub fn now() -> i64 {
    i64::try_from(vivianne_runtime::automation::now_ms()).unwrap_or(i64::MAX)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    pub occurrence_at: i64,
    pub delivered_at: i64,
    pub thread: String,
    /// The conversation it went to is still saved, so it can be opened.
    pub kept: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub title: String,
    pub prompt: String,
    /// `enabled`, `paused` or `ended`.
    pub state: String,
    pub next_at: i64,
    /// Asked to run, waiting for its conversation to be free.
    pub queued: bool,
    /// Needed to pause or resume it: a task changed since is left alone.
    pub updated_at: i64,
    /// Newest last.
    pub deliveries: Vec<Delivery>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct List {
    pub rows: Vec<Row>,
    /// How many tasks there are, listed or not.
    pub total: usize,
    /// There are ended tasks to clear.
    pub has_ended: bool,
}

fn state_word(state: State) -> &'static str {
    match state {
        State::Enabled => "enabled",
        State::Paused => "paused",
        State::Ended => "ended",
    }
}

/// # Errors
/// A word that names no state.
pub fn wanted(word: Option<&str>) -> Result<Option<State>, String> {
    match word {
        None => Ok(None),
        Some(word) => State::ALL
            .into_iter()
            .find(|s| state_word(*s) == word)
            .map(Some)
            .ok_or_else(|| format!("There is no task state called {word}.")),
    }
}

fn all(store: &Store) -> Result<Vec<Entry>, StoreError> {
    let mut all = Vec::new();
    loop {
        let (page, total) = store.list(None, all.len(), MAX_PAGE)?;
        let more = !page.is_empty();
        all.extend(page);
        if !more || all.len() >= total {
            return Ok(all);
        }
    }
}

fn row(entry: &Entry, at: i64, kept: &dyn Fn(&str) -> bool) -> Row {
    Row {
        id: entry.task.id.clone(),
        title: entry.task.title.clone(),
        prompt: entry.task.prompt.clone(),
        state: state_word(board::state(entry, at)).to_owned(),
        next_at: entry.task.scheduled_at,
        queued: board::is_queued(&entry.task.id),
        updated_at: entry.task.updated_at,
        deliveries: entry
            .deliveries
            .iter()
            .map(|d| Delivery {
                occurrence_at: d.occurrence_at,
                delivered_at: d.delivered_at,
                thread: d.session_id.clone(),
                kept: kept(&d.session_id),
            })
            .collect(),
    }
}

/// The tasks in the wanted state (none: any) that hold the query.
///
/// # Errors
/// A store that cannot be read.
pub fn list_in(store: &Store, filter: Option<State>, query: &str, at: i64) -> Result<List, String> {
    let entries = all(store).map_err(|e| e.to_string())?;
    Ok(List {
        rows: entries
            .iter()
            .filter(|e| board::shown(e, filter, query, at))
            .map(|e| row(e, at, &|id| vivianne_runtime::store::exists(id)))
            .collect(),
        total: entries.len(),
        has_ended: entries.iter().any(|e| board::state(e, at) == State::Ended),
    })
}

/// Pauses or resumes the task as it was seen.
///
/// # Errors
/// It changed or went since, or a failed write.
pub fn set_active_in(
    store: &Store,
    id: &str,
    active: bool,
    seen: i64,
    at: i64,
) -> Result<(), String> {
    let patch = Patch {
        active: Some(active),
        ..Patch::default()
    };
    store
        .edit(id, &patch, Some(seen), at)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Deletes the task and its delivery records. The interface asks first.
///
/// # Errors
/// No such task, or a failed write.
pub fn delete_in(store: &Store, id: &str) -> Result<(), String> {
    board::dequeue(id);
    store.delete(id, None).map_err(|e| e.to_string())
}

/// How many went. The interface asks first.
///
/// # Errors
/// A store that cannot be read or written.
pub fn clear_ended_in(store: &Store, at: i64) -> Result<usize, String> {
    board::clear_ended(store, at).map_err(|e| e.to_string())
}

/// Delivers the task as soon as its conversation is free; the schedule does not move.
pub fn run_now(id: &str) {
    board::ask_to_run(id);
}

#[cfg(test)]
mod tests;
