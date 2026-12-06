//! Keeping writers from undoing each other (the state file, the entries file, one fact extraction at a time per
//! project), and forgetting one memory.

use std::collections::HashSet;
use std::sync::Mutex;

use crate::store::{self, USER_ROOT};
use crate::{MemoryEntry, MemoryState};

static STATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Held by whoever is appending to or rewriting an entries file.
pub(crate) static ENTRIES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Reads the state, changes it and writes it back with nobody else in between.
pub(crate) async fn update_state(
    root: &str,
    change: impl FnOnce(&mut MemoryState),
) -> Result<MemoryState, String> {
    let _held = STATE.lock().await;
    let mut state = crate::read_state(root).await;
    change(&mut state);
    crate::write_state(root, &state).await?;
    Ok(state)
}

/// Rewrites the entries file with only what `keep` accepts. How many went.
pub(crate) async fn retain_entries(
    root: &str,
    keep: impl Fn(&MemoryEntry) -> bool,
) -> Result<usize, String> {
    let _held = ENTRIES.lock().await;
    let entries = crate::read_entries(root).await;
    let before = entries.len();
    let kept: Vec<MemoryEntry> = entries.into_iter().filter(|e| keep(e)).collect();
    let gone = before - kept.len();
    if gone > 0 {
        crate::write_entries(root, &kept).await?;
    }
    Ok(gone)
}

static EXTRACTING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// The right to extract facts from one project's notes, given back when dropped.
pub(crate) struct Extracting(String);

impl Extracting {
    /// `None` while an extraction for `root` is already under way.
    pub(crate) fn claim(root: &str) -> Option<Self> {
        let mut busy = EXTRACTING.lock().unwrap_or_else(|e| e.into_inner());
        busy.get_or_insert_with(HashSet::new)
            .insert(root.to_owned())
            .then(|| Self(root.to_owned()))
    }
}

impl Drop for Extracting {
    fn drop(&mut self) {
        let mut busy = EXTRACTING.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(busy) = busy.as_mut() {
            busy.remove(&self.0);
        }
    }
}

/// The fewest characters of an id that name one memory.
const SHORTEST_ID: usize = 6;

/// Forgets the one memory whose id starts with `id`, in this project's store or the user's own, and gives back what
/// it said.
///
/// # Errors
/// An id too short to be safe, one nothing has, or one several memories share.
pub async fn forget_id(root: &str, id: &str) -> Result<String, String> {
    let id = id.trim();
    if id.len() < SHORTEST_ID {
        return Err(
            "give at least the first six characters of the id, as recall shows it".to_owned(),
        );
    }
    let mut found = Vec::new();
    for place in [root, USER_ROOT] {
        if !store::memory_dir(place).join("memory.db").exists() {
            continue;
        }
        for entry in store::all_entries(place).await? {
            if entry.id.starts_with(id) {
                found.push((place, entry));
            }
        }
    }
    let [(place, entry)] = found.as_slice() else {
        return Err(if found.is_empty() {
            "no memory has that id".to_owned()
        } else {
            "more than one memory has an id starting like that: give more of it".to_owned()
        });
    };
    store::delete_entry(place, &entry.id).await?;
    retain_entries(place, |e| e.id != entry.id).await?;
    crate::sleep::mark_dirty(place);
    Ok(entry.text.clone())
}
