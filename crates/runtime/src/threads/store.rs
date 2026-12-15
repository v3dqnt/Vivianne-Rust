//! Threads kept on disk under `~/.viv/agent/threads/`, so a conversation survives closing the app. A thread belongs to the
//! project folder it was started in. Each is an append-only log, `<id>.jsonl` (see [`crate::log`]); a thread an older
//! build saved as `<id>.json` is carried forward on first read and its source kept beside it.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use vivianne_core::{Message, Mode};

use crate::{formats, log};

/// One conversation as saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedThread {
    pub id: String,
    /// The project folder it was started in.
    pub workspace: String,
    pub title: String,
    /// `user` when the person named it, `auto` otherwise (see [`crate::title`]).
    pub title_source: String,
    pub provider: String,
    pub model: String,
    #[serde(default)]
    pub mode: Mode,
    /// Seconds since 1970.
    pub updated_at: u64,
    pub history: Vec<Message>,
    /// The conversation this one was branched from, if it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Parent>,
}

/// Where a branched conversation came from: the thread, and the turn it was cut before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parent {
    pub thread: String,
    pub turn: usize,
}

/// A thread as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub updated_at: u64,
}

#[must_use]
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// An id is a file name, so only the characters a uuid has are allowed: it can never name another folder.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Whether a conversation is still saved.
#[must_use]
pub fn exists(id: &str) -> bool {
    default_dir().is_ok_and(|dir| dir.join(format!("{id}.json")).is_file())
}

fn default_dir() -> Result<PathBuf, String> {
    Ok(vivianne_ai::paths::viv_agent_dir()?.join("threads"))
}

/// Saves `thread`, replacing an earlier save of it.
pub fn save(thread: &SavedThread) -> Result<(), String> {
    save_in(&default_dir()?, thread)
}

/// The threads started in `workspace`, newest first. Files that cannot be read are skipped, never fatal.
#[must_use]
pub fn list(workspace: &str) -> Vec<Summary> {
    default_dir()
        .map(|dir| list_in(&dir, workspace))
        .unwrap_or_default()
}

/// What a thread's row says when the pointer rests on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadInfo {
    /// Where it came from, in words: made here, or branched from another thread.
    pub origin: String,
    pub provider: String,
    pub model: String,
    pub mode: String,
    /// How many times the person wrote.
    pub turns: usize,
    pub updated_at: u64,
    pub workspace: String,
}

/// Which threads were brought in from a coding agent, and from which. Not a `.json`, so it is never read as a thread.
const IMPORTS: &str = "imports.map";

fn imports_in(dir: &Path) -> std::collections::HashMap<String, String> {
    std::fs::read_to_string(dir.join(IMPORTS))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn mark_imported_in(dir: &Path, id: &str, agent: &str) -> Result<(), String> {
    let mut all = imports_in(dir);
    all.insert(id.to_owned(), agent.to_owned());
    let text = serde_json::to_string(&all).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(IMPORTS), text).map_err(|e| e.to_string())
}

/// Records that thread `id` came from the coding agent `agent`.
pub fn mark_imported(id: &str, agent: &str) -> Result<(), String> {
    mark_imported_in(&default_dir()?, id, agent)
}

fn info_in(dir: &Path, id: &str) -> Option<ThreadInfo> {
    let saved = load_in(dir, id)?;
    let imported = imports_in(dir).remove(id);
    let origin = match &saved.parent {
        _ if imported.is_some() => format!("Imported from {}", imported.unwrap_or_default()),
        Some(parent) => {
            let from = load_in(dir, &parent.thread).map_or_else(
                || "another thread".to_owned(),
                |p| format!("\"{}\"", p.title),
            );
            format!("Branched in Vivianne from {from}")
        }
        None => "Created in Vivianne".to_owned(),
    };
    Some(ThreadInfo {
        origin,
        provider: saved.provider.clone(),
        model: saved.model.clone(),
        mode: format!("{:?}", saved.mode).to_lowercase(),
        turns: saved
            .history
            .iter()
            .filter(|m| m.role == vivianne_core::Role::User && m.context.is_none())
            .count(),
        updated_at: saved.updated_at,
        workspace: saved.workspace,
    })
}

/// What to show about thread `id` on hover.
#[must_use]
pub fn info(id: &str) -> Option<ThreadInfo> {
    info_in(&default_dir().ok()?, id)
}

#[must_use]
pub fn load(id: &str) -> Option<SavedThread> {
    load_in(&default_dir().ok()?, id)
}

pub fn delete(id: &str) -> Result<(), String> {
    delete_in(&default_dir()?, id)
}

/// Starts a new thread from `id` as it was before its turn `before_turn` (1 is the whole conversation left out), to take
/// the conversation another way. The original is untouched; the new thread is saved and returned.
pub fn fork(id: &str, before_turn: usize) -> Result<SavedThread, String> {
    fork_in(&default_dir()?, id, before_turn)
}

fn fork_in(dir: &Path, id: &str, before_turn: usize) -> Result<SavedThread, String> {
    let original = load_in(dir, id).ok_or_else(|| format!("there is no saved thread {id}"))?;
    let history = crate::session::fork_before(&original.history, before_turn)
        .ok_or_else(|| format!("thread {id} has no turn {before_turn} to fork before"))?;
    let forked = SavedThread {
        id: uuid::Uuid::new_v4().to_string(),
        title: format!("{} (fork)", original.title),
        // A name the person did not choose would be replaced by a generated one; this one says what it is.
        title_source: "user".to_owned(),
        updated_at: now(),
        history,
        parent: Some(Parent {
            thread: original.id.clone(),
            turn: before_turn,
        }),
        ..original
    };
    save_in(dir, &forked)?;
    Ok(forked)
}

fn save_in(dir: &Path, thread: &SavedThread) -> Result<(), String> {
    if !valid_id(&thread.id) {
        return Err(format!("not a thread id: {}", thread.id));
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // A file written by a newer Vivianne is not written over by an older one: that would drop what only it knows.
    let legacy = legacy_path(dir, &thread.id);
    let has_log = log::path_of(dir, &thread.id).exists();
    if !has_log
        && let Some(Ok(value)) = std::fs::read_to_string(&legacy)
            .ok()
            .map(|t| serde_json::from_str::<Value>(&t))
        && let formats::Classification::Unsupported { version } = formats::classify(&value)
    {
        return Err(formats::FormatError::Unsupported { version }.to_string());
    }
    // What the desktop showed is not kept.
    // A save from a screen that does not know the thread is a branch must not forget where it came from.
    let parent = thread
        .parent
        .clone()
        .or_else(|| log::parent_of(dir, &thread.id));
    let kept = SavedThread {
        history: crate::history::without_desktop_content(&thread.history),
        parent,
        ..thread.clone()
    };
    log::write(dir, &kept)?;
    if !has_log {
        retire_legacy(dir, &thread.id, 1);
    }
    Ok(())
}

fn legacy_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

/// The one-file form an older build wrote is kept as `<id>.v<N>.bak` once the log holds the thread.
fn retire_legacy(dir: &Path, id: &str, from: u32) {
    let legacy = legacy_path(dir, id);
    let backup = dir.join(format!("{id}.v{from}.bak"));
    if backup.exists() {
        let _ = std::fs::remove_file(&legacy);
    } else {
        let _ = std::fs::rename(&legacy, &backup);
    }
}

/// The ids of the threads in `dir`: every `<id>.jsonl` and every older `<id>.json`, each once.
fn ids_in(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let ids: std::collections::BTreeSet<String> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json" || x == "jsonl"))
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_owned()))
        // `<id>.proj.json` and the like are not threads.
        .filter(|id| valid_id(id))
        .collect();
    ids.into_iter().collect()
}

/// Saves into `dir` (for the query module's tests).
#[cfg(test)]
pub(crate) fn save_to(dir: &Path, thread: &SavedThread) -> Result<(), String> {
    save_in(dir, thread)
}

/// Deletes a thread inside `dir` (for the query module's tests).
#[cfg(test)]
pub(crate) fn delete_to(dir: &Path, id: &str) -> Result<(), String> {
    delete_in(dir, id)
}

/// Branches a thread inside `dir` (for the query module's tests).
#[cfg(test)]
pub(crate) fn fork_to(dir: &Path, id: &str, before_turn: usize) -> Result<SavedThread, String> {
    fork_in(dir, id, before_turn)
}

/// Every readable thread in `dir`, in id order. For the query module; one that cannot be read is left out.
pub(crate) fn all_in(dir: &Path) -> Vec<SavedThread> {
    ids_in(dir)
        .into_iter()
        .filter_map(|id| load_in(dir, &id))
        .collect()
}

/// One thread in `dir`, with why it could not be read.
pub(crate) fn read_thread_in(dir: &Path, id: &str) -> Result<Option<SavedThread>, String> {
    read_in(dir, id)
}

/// The generation the thread's active log is on (1 until a history has been condensed or rewound).
pub(crate) fn generation_in(dir: &Path, id: &str) -> u32 {
    log::read(dir, id)
        .ok()
        .flatten()
        .map_or(1, |loaded| loaded.generation)
}

/// The directory threads are kept in.
pub(crate) fn threads_dir() -> Result<PathBuf, String> {
    default_dir()
}

/// The generations kept for a thread (the older states of its log), oldest first.
#[must_use]
pub fn generations(id: &str) -> Vec<u32> {
    default_dir()
        .map(|dir| log::generations(&dir, id))
        .unwrap_or_default()
}

/// A kept generation, as the thread stood when it was condensed or rewound.
pub fn load_generation(id: &str, generation: u32) -> Result<Option<SavedThread>, String> {
    if !valid_id(id) {
        return Ok(None);
    }
    log::read_generation(&default_dir()?, id, generation)
}

/// Why a saved file was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    pub why: String,
}

/// Reads one saved thread, carrying an older format forward (the original file is kept beside it as `<id>.v<N>.bak`
/// the first time) and saying why when it cannot be read. `Ok(None)` when there is no such file.
fn read_in(dir: &Path, id: &str) -> Result<Option<SavedThread>, String> {
    if !valid_id(id) {
        return Ok(None);
    }
    if let Some(read) = log::read(dir, id)? {
        return Ok(Some(read.thread));
    }
    let path = legacy_path(dir, id);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let parsed: Value = serde_json::from_str(&text).map_err(|e| format!("not valid JSON: {e}"))?;
    let restored = formats::restore(parsed).map_err(|e| e.to_string())?;
    let thread: SavedThread = serde_json::from_value(restored.value.clone())
        .map_err(|e| format!("not a saved conversation: {e}"))?;
    // Carried forward on disk too, as a log, with the source kept: nothing is lost if the new form turns out wrong.
    let from = restored.migrated_from.unwrap_or(1);
    let backup = dir.join(format!("{id}.v{from}.bak"));
    if !backup.exists() {
        let _ = std::fs::write(&backup, &text);
    }
    if log::write(dir, &thread).is_ok() {
        retire_legacy(dir, id, from);
    }
    Ok(Some(thread))
}

fn load_in(dir: &Path, id: &str) -> Option<SavedThread> {
    read_in(dir, id).ok().flatten()
}

/// The saved files that cannot be read, each with the reason: damaged, or written by a newer Vivianne. They are never
/// deleted or rewritten, only reported (`viv doctor`).
#[must_use]
pub fn problems() -> Vec<Problem> {
    default_dir()
        .map(|dir| problems_in(&dir))
        .unwrap_or_default()
}

fn problems_in(dir: &Path) -> Vec<Problem> {
    let mut found: Vec<Problem> = ids_in(dir)
        .into_iter()
        .filter_map(|id| {
            let file = if log::path_of(dir, &id).exists() {
                format!("{id}.jsonl")
            } else {
                format!("{id}.json")
            };
            read_in(dir, &id).err().map(|why| Problem { file, why })
        })
        .collect();
    found.sort_by(|a, b| a.file.cmp(&b.file));
    found
}

/// The right to write `id` while a run works on it; another process that asks is refused until this is dropped.
pub fn lease(id: &str) -> Result<crate::lease::Lease, crate::lease::LeaseError> {
    if !valid_id(id) {
        return Err(crate::lease::LeaseError::Io(format!(
            "not a thread id: {id}"
        )));
    }
    let dir = default_dir().map_err(crate::lease::LeaseError::Io)?;
    crate::lease::Lease::take(&dir, id)
}

/// Makes the conversation as it stands durable, in the middle of a run: the history is written now, so a crash loses
/// at most the step in flight. An existing thread keeps its title and settings; a first checkpoint makes the thread.
pub fn checkpoint(
    id: &str,
    workspace: &str,
    provider: &str,
    model: &str,
    mode: Mode,
    history: &[Message],
) -> Result<(), String> {
    checkpoint_in(
        &default_dir()?,
        id,
        workspace,
        provider,
        model,
        mode,
        history,
    )
}

fn checkpoint_in(
    dir: &Path,
    id: &str,
    workspace: &str,
    provider: &str,
    model: &str,
    mode: Mode,
    history: &[Message],
) -> Result<(), String> {
    let thread = match read_in(dir, id)? {
        Some(existing) => SavedThread {
            history: history.to_vec(),
            updated_at: now(),
            ..existing
        },
        None => SavedThread {
            id: id.to_owned(),
            workspace: workspace.to_owned(),
            title: crate::title::first_ask(history).map_or_else(
                || "New conversation".to_owned(),
                crate::title::fallback_title,
            ),
            title_source: "auto".to_owned(),
            provider: provider.to_owned(),
            model: model.to_owned(),
            mode,
            updated_at: now(),
            history: history.to_vec(),
            parent: None,
        },
    };
    save_in(dir, &thread)
}

/// Every saved thread, with the project folder it was started in, newest first. For a remote client that does not
/// know which projects this machine has.
#[must_use]
pub fn list_everywhere() -> Vec<(String, Summary)> {
    let Ok(dir) = default_dir() else {
        return Vec::new();
    };
    let mut found: Vec<(String, Summary)> = ids_in(&dir)
        .into_iter()
        .filter_map(|id| load_in(&dir, &id))
        .filter(|t| !t.history.is_empty())
        .map(|t| {
            (
                t.workspace,
                Summary {
                    id: t.id,
                    title: t.title,
                    updated_at: t.updated_at,
                },
            )
        })
        .collect();
    found.sort_by(|a, b| {
        b.1.updated_at
            .cmp(&a.1.updated_at)
            .then_with(|| a.1.id.cmp(&b.1.id))
    });
    found
}

fn list_in(dir: &Path, workspace: &str) -> Vec<Summary> {
    let mut found: Vec<Summary> = ids_in(dir)
        .into_iter()
        .filter_map(|id| load_in(dir, &id))
        .filter(|t| t.workspace == workspace && !t.history.is_empty())
        .map(|t| Summary {
            id: t.id,
            title: t.title,
            updated_at: t.updated_at,
        })
        .collect();
    found.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    found
}

fn delete_in(dir: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err(format!("not a thread id: {id}"));
    }
    log::remove(dir, id)?;
    crate::projection::forget(dir, id);
    match std::fs::remove_file(legacy_path(dir, id)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "store_parent_tests.rs"]
mod parent_tests;
