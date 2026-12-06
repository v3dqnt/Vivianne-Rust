//! Old threads shrink. A conversation nobody has touched for three months keeps its name, and its messages, tool calls
//! and results are replaced by a context file (see [`digest`]) and a short summary. Opening it again gives the model
//! that file, so the work can be picked up from what it says.
//!
//! Nothing here is hasty with a person's conversation:
//! - only a thread untouched for [`AGE`], not being written (no lease), not the parent of a fork;
//! - the context file and a compressed copy of the whole thread are written and read back before the log is replaced;
//! - the compressed copy is kept for [`GRACE`] more, and [`restore`] puts the thread back as it last stood while it is
//!   there (earlier condensed states of the log are not part of the copy).
//!
//! The kept text is one ordinary assistant message, so the thread list, search, export, forking and the model's context
//! all handle it like any other, and a later compaction summarises it instead of dropping it.

pub mod digest;

use std::path::{Path, PathBuf};

use vivianne_core::{Message, Role};

use crate::store::{SavedThread, now};
use crate::{lease, log, pack, store};

pub use digest::Digest;

/// Seconds a thread must have been untouched: 90 days.
pub const AGE: u64 = 90 * 86_400;
/// Seconds the compressed copy of the whole thread is kept after the thread was shrunk: 30 days.
pub const GRACE: u64 = 30 * 86_400;
/// The most a thread is allowed to unpack to when it is restored.
const MOST: usize = 512 * 1024 * 1024;

fn folder(dir: &Path) -> PathBuf {
    dir.join("dormant")
}

fn context_file(dir: &Path, id: &str) -> PathBuf {
    folder(dir).join(format!("{id}.ctx.zst"))
}

fn full_file(dir: &Path, id: &str) -> PathBuf {
    folder(dir).join(format!("{id}.full.zst"))
}

/// Whether the thread has already been shrunk.
#[must_use]
pub fn is_shrunk(thread: &SavedThread) -> bool {
    // Exactly what [`shrunk`] writes: one assistant message that ends with the mark. A thread that was shrunk and then
    // opened and used again has more in it, and may be shrunk once more when it goes quiet again.
    matches!(thread.history.as_slice(), [only] if only.role == Role::Assistant && only.text.trim_end().ends_with(digest::MARK))
}

/// Whether `thread` may be shrunk at `at` seconds: old enough, with something in it, and not already shrunk.
#[must_use]
pub fn is_due(thread: &SavedThread, at: u64) -> bool {
    !thread.history.is_empty() && at.saturating_sub(thread.updated_at) >= AGE && !is_shrunk(thread)
}

/// The threads that were branched from another: those parents are left whole, so a fork's source stays readable.
fn parents(dir: &Path) -> std::collections::BTreeSet<String> {
    store::all_in(dir)
        .into_iter()
        .filter_map(|t| log::parent_of(dir, &t.id))
        .map(|p| p.thread)
        .collect()
}

/// The threads in the threads folder that are due to be shrunk, oldest first, and may be.
#[must_use]
pub fn candidates(at: u64) -> Vec<String> {
    let Ok(dir) = store::threads_dir() else {
        return Vec::new();
    };
    candidates_in(&dir, at)
}

fn candidates_in(dir: &Path, at: u64) -> Vec<String> {
    let kept = parents(dir);
    let mut found: Vec<(u64, String)> = store::all_in(dir)
        .into_iter()
        .filter(|t| is_due(t, at) && !kept.contains(&t.id))
        .map(|t| (t.updated_at, t.id))
        .collect();
    found.sort();
    found.into_iter().map(|(_, id)| id).collect()
}

/// The thread as it should be saved once shrunk: its name and dates as they were, and two messages, the summary a
/// person reads and the context file the model reads.
fn shrunk(thread: &SavedThread, digest: &Digest) -> SavedThread {
    SavedThread {
        history: vec![Message::new(Role::Assistant, digest::render(digest))],
        ..thread.clone()
    }
}

/// Shrinks one thread, with `digest` as its context file (prose included).
///
/// # Errors
/// Why it was left as it was: not due, in use, a fork's source, or a file that could not be written and read back.
pub fn shrink(id: &str, digest: &Digest) -> Result<(), String> {
    shrink_in(&store::threads_dir()?, id, digest, now())
}

fn shrink_in(dir: &Path, id: &str, digest: &Digest, at: u64) -> Result<(), String> {
    let thread =
        store::read_thread_in(dir, id)?.ok_or_else(|| format!("there is no thread {id}"))?;
    if !is_due(&thread, at) {
        return Err("it is not old enough, or it is already shrunk".to_owned());
    }
    if parents(dir).contains(id) {
        return Err("another thread was branched from it".to_owned());
    }
    // Held while the log is replaced, so no run writes the thread in between.
    let _held = lease::Lease::take(dir, id).map_err(|_| "it is in use".to_owned())?;
    let whole = serde_json::to_vec(&thread).map_err(|e| e.to_string())?;
    let context = serde_json::to_vec(digest).map_err(|e| e.to_string())?;
    pack::write_file(&full_file(dir, id), &pack::pack(&whole)?)?;
    pack::write_file(&context_file(dir, id), &pack::pack(&context)?)?;
    // Both are read back before anything is replaced.
    let back_whole = pack::unpack(
        &std::fs::read(full_file(dir, id)).map_err(|e| e.to_string())?,
        MOST,
    )?;
    let back_context = pack::unpack(
        &std::fs::read(context_file(dir, id)).map_err(|e| e.to_string())?,
        MOST,
    )?;
    if back_whole != whole || back_context != context {
        return Err(
            "what was written did not read back the same, so the thread was left whole".to_owned(),
        );
    }
    let small = shrunk(&thread, digest);
    log::remove(dir, id)?;
    if let Err(why) = log::write(dir, &small) {
        // The thread must never be lost to a failed write: put the whole one back.
        let _ = log::write(dir, &thread);
        return Err(why);
    }
    Ok(())
}

/// The context file of a shrunk thread.
#[must_use]
pub fn context_of(id: &str) -> Option<Digest> {
    let dir = store::threads_dir().ok()?;
    let bytes = pack::unpack(&std::fs::read(context_file(&dir, id)).ok()?, MOST).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// A shrunk thread whose whole copy is still kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archived {
    pub id: String,
    pub title: String,
    /// Whole days the copy is still kept, at least one.
    pub days_left: u64,
}

/// The shrunk threads that can still be put back, the ones whose copy goes soonest first.
#[must_use]
pub fn restorable() -> Vec<Archived> {
    let Ok(dir) = store::threads_dir() else {
        return Vec::new();
    };
    restorable_in(&dir, now())
}

fn restorable_in(dir: &Path, at: u64) -> Vec<Archived> {
    let Ok(entries) = std::fs::read_dir(folder(dir)) else {
        return Vec::new();
    };
    let mut found: Vec<Archived> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let id = name.strip_suffix(".full.zst")?.to_owned();
            let kept_since = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs();
            let left = GRACE.checked_sub(at.saturating_sub(kept_since))?;
            let thread = store::read_thread_in(dir, &id).ok()??;
            is_shrunk(&thread).then(|| Archived {
                id,
                title: thread.title,
                days_left: left.div_ceil(86_400).max(1),
            })
        })
        .collect();
    found.sort_by(|a, b| a.days_left.cmp(&b.days_left).then_with(|| a.id.cmp(&b.id)));
    found
}

/// Puts a shrunk thread back whole, while its compressed copy is still kept. It counts as touched now, so it does not
/// shrink again the next day.
///
/// # Errors
/// There is no copy any more, it is damaged, the thread was opened and used since it shrank, or it is in use.
pub fn restore(id: &str) -> Result<(), String> {
    restore_in(&store::threads_dir()?, id, now())
}

fn restore_in(dir: &Path, id: &str, at: u64) -> Result<(), String> {
    let bytes = std::fs::read(full_file(dir, id))
        .map_err(|_| "the whole conversation is no longer kept".to_owned())?;
    let mut thread: SavedThread =
        serde_json::from_slice(&pack::unpack(&bytes, MOST)?).map_err(|e| e.to_string())?;
    let _held = lease::Lease::take(dir, id).map_err(|_| "it is in use".to_owned())?;
    // A conversation carried on since it shrank holds newer work than the copy; putting the copy back would lose it.
    let now_thread =
        store::read_thread_in(dir, id)?.ok_or_else(|| format!("there is no thread {id}"))?;
    if !is_shrunk(&now_thread) {
        return Err(
            "the conversation was opened and carried on, so it is already whole".to_owned(),
        );
    }
    thread.updated_at = at;
    log::remove(dir, id)?;
    log::write(dir, &thread)?;
    let _ = std::fs::remove_file(full_file(dir, id));
    let _ = std::fs::remove_file(context_file(dir, id));
    Ok(())
}

/// Deletes the compressed copies that have been kept longer than [`GRACE`]. Returns how many went.
#[must_use]
pub fn forget_old_copies(at: u64) -> usize {
    let Ok(dir) = store::threads_dir() else {
        return 0;
    };
    forget_old_copies_in(&dir, at)
}

fn forget_old_copies_in(dir: &Path, at: u64) -> usize {
    let Ok(entries) = std::fs::read_dir(folder(dir)) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".full.zst"))
        .filter(|e| {
            e.metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .is_some_and(|age| at.saturating_sub(age.as_secs()) >= GRACE)
        })
        .filter(|e| std::fs::remove_file(e.path()).is_ok())
        .count()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
