//! The memories that are open: one connection each, used off the async threads.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use crate::facts::{Forgotten, Memory};
use crate::state::{self, USER_ROOT};

pub(crate) const FILE: &str = "facts.db";

type Open = Arc<Mutex<Memory>>;

static OPEN: LazyLock<Mutex<HashMap<String, Open>>> = LazyLock::new(Default::default);

fn open(root: &str) -> Result<Open, String> {
    let mut all = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(open) = all.get(root) {
        return Ok(open.clone());
    }
    let dir = state::dir(root);
    std::fs::create_dir_all(&dir).map_err(|e| format!("memory could not be opened: {e}"))?;
    let memory =
        Memory::open(&dir.join(FILE)).map_err(|e| format!("memory could not be opened: {e}"))?;
    memory
        .take_in(|| crate::old::read(&dir, root == USER_ROOT))
        .map_err(|e| format!("the older memory was not taken in: {e}"))?;
    let memory = Arc::new(Mutex::new(memory));
    all.insert(root.to_owned(), memory.clone());
    Ok(memory)
}

/// Whether there is anything to read. Looking never makes a memory.
pub(crate) fn exists(root: &str) -> bool {
    let dir = state::dir(root);
    dir.join(FILE).exists() || dir.join(crate::old::FILE).exists()
}

/// Works on a memory, which is made if there is none.
pub(crate) async fn with<T: Send + 'static>(
    root: &str,
    work: impl FnOnce(&Memory) -> rusqlite::Result<T> + Send + 'static,
) -> Result<T, String> {
    let root = root.to_owned();
    tokio::task::spawn_blocking(move || {
        let memory = open(&root)?;
        let memory = memory.lock().unwrap_or_else(PoisonError::into_inner);
        work(&memory).map_err(|e| format!("memory failed: {e}"))
    })
    .await
    .map_err(|e| format!("memory failed: {e}"))?
}

/// Reads a memory. Nothing when there is none, or when it cannot be read.
pub(crate) async fn look<T: Default + Send + 'static>(
    root: &str,
    work: impl FnOnce(&Memory) -> rusqlite::Result<T> + Send + 'static,
) -> T {
    if !exists(root) {
        return T::default();
    }
    with(root, work).await.unwrap_or_else(|why| {
        log::warn!("[memory] {why}");
        T::default()
    })
}

/// The fewest characters of an id that name one memory.
const SHORTEST_ID: usize = 6;

/// Forgets the one memory whose id starts with `id`, in this project's memory or the person's own, and gives back
/// what it said. It goes from every project's notes and from the older memory's files too.
///
/// # Errors
/// An id too short to be safe, one nothing has, or one several memories share.
pub async fn forget_id(root: &str, id: &str) -> Result<String, String> {
    let id = id.trim().to_owned();
    if id.len() < SHORTEST_ID {
        return Err(
            "give at least the first six characters of the id, as recall shows it".to_owned(),
        );
    }
    let mut why = "no memory has that id";
    for place in [USER_ROOT, root] {
        if !exists(place) {
            continue;
        }
        let one = id.clone();
        match with(place, move |m| m.forget_one(&one)).await? {
            Ok(gone) => {
                everywhere(root, place, &gone).await;
                return Ok(gone.text);
            }
            Err(reason) if reason != "no memory has that id" => why = reason,
            Err(_) => {}
        }
    }
    Err(why.to_owned())
}

/// Removes what was forgotten from the other places it may stand.
async fn everywhere(root: &str, place: &str, gone: &Forgotten) {
    let mut dirs = vec![state::dir(USER_ROOT), state::dir(root)];
    if place == USER_ROOT {
        // Said of the person, it may stand in the notes of any project.
        let words = gone.words.clone();
        look(root, move |m| m.forget_notes(&words)).await;
        let own = state::dir(root);
        let projects = own.parent().and_then(std::path::Path::parent);
        for entry in projects
            .and_then(|p| std::fs::read_dir(p).ok())
            .into_iter()
            .flatten()
            .flatten()
        {
            let dir = entry.path().join("memory");
            if dir != own && dir.is_dir() {
                dirs.push(dir);
            }
        }
    }
    let gone = gone.clone();
    let done = tokio::task::spawn_blocking(move || {
        for (at, dir) in dirs.iter().enumerate() {
            if at > 1
                && dir.join(FILE).exists()
                && let Err(e) =
                    Memory::open(&dir.join(FILE)).and_then(|m| m.forget_notes(&gone.words))
            {
                log::warn!("[memory] a project's notes may still hold what was forgotten: {e}");
            }
            if let Err(e) = crate::old::forget(dir, &gone) {
                log::warn!("[memory] the older memory may still hold what was forgotten: {e}");
            }
        }
    });
    let _ = done.await;
}

/// Erases a memory with everything in its folder. Whether there was one.
///
/// # Errors
/// The folder could not be removed.
pub async fn purge(root: &str) -> Result<bool, String> {
    let dir = state::dir(root);
    if !dir.exists() {
        return Ok(false);
    }
    // An open file cannot be removed on Windows.
    let open = OPEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(root);
    drop(open);
    // Something may still be reading it, for a moment.
    let mut tries = 0;
    loop {
        match tokio::fs::remove_dir_all(&dir).await {
            Ok(()) => return Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(true),
            Err(e) if tries == 20 => return Err(format!("the memory could not be erased: {e}")),
            Err(_) => tokio::time::sleep(std::time::Duration::from_millis(100)).await,
        }
        tries += 1;
    }
}

/// How much a memory holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Size {
    pub facts: u32,
    pub notes: u32,
    pub bytes: u64,
}

pub async fn size(root: &str) -> Size {
    let (facts, notes) = look(root, |m| Ok((m.count()?, m.count_notes()?))).await;
    Size {
        facts: u32::try_from(facts).unwrap_or(u32::MAX),
        notes: u32::try_from(notes).unwrap_or(u32::MAX),
        bytes: std::fs::metadata(state::dir(root).join(FILE)).map_or(0, |m| m.len()),
    }
}
