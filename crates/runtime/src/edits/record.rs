//! Recording from the agent loop: what is looked at around each tool call and at a run's two ends, who it is put
//! down to, and how an agent's subagents record into the same history. Failures are logged and never fail a run.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use vivianne_core::Message;

use super::project::Project;
use super::store::{Error, Origin, Source};

/// The longest first line of a message kept with its changes.
const PROMPT_MOST: usize = 120;

/// One project's history as every recorder of it in this process shares it, with how many runs are working in it.
struct Shared {
    project: Project,
    running: AtomicUsize,
}

static OPEN: Mutex<Option<HashMap<String, Weak<Shared>>>> = Mutex::new(None);

/// What an agent records its changes with.
#[derive(Clone)]
pub struct Recording {
    shared: Arc<Shared>,
    /// The folder a tool's relative paths are from.
    folder: PathBuf,
}

impl std::fmt::Debug for Recording {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recording")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

/// A run that is working; dropping it says it is over.
pub struct Running(Arc<Shared>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.running.fetch_sub(1, Ordering::SeqCst);
    }
}

tokio::task_local! {
    static CURRENT: (Recording, Origin);
}

/// Runs `work` so that an agent built inside it (a subagent) can record as its parent does.
pub async fn scope<F: Future>(recording: Recording, origin: Origin, work: F) -> F::Output {
    CURRENT.scope((recording, origin), work).await
}

/// The recording and origin of the agent whose tool call this is, if it records.
#[must_use]
pub fn current() -> Option<(Recording, Origin)> {
    CURRENT.try_with(Clone::clone).ok()
}

/// What caused the changes of the turn that answers `history`.
#[must_use]
pub fn origin_of(thread: Option<String>, history: &[Message]) -> Origin {
    let prompt = history
        .iter()
        .rev()
        .find(|m| m.is_typed())
        .and_then(|m| m.text.lines().map(str::trim).find(|line| !line.is_empty()))
        .map(|line| {
            crate::secrets::mask(line)
                .chars()
                .take(PROMPT_MOST)
                .collect()
        });
    Origin {
        thread,
        turn: Some(vivianne_context::time::turn_of(history) as u64),
        prompt,
    }
}

impl Recording {
    /// The recording for an agent working in `folder`, under the person's Vivianne folder.
    ///
    /// # Errors
    /// The history cannot be used, or is a newer build's.
    pub fn for_folder(folder: &Path) -> Result<Self, Error> {
        let key = super::project::key_of(folder);
        let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        let open = open.get_or_insert_with(HashMap::new);
        // One count of runs for each working folder: two worktrees share a history, not their files.
        let named = format!("{key}\n{}", folder.display());
        let shared = match open.get(&named).and_then(Weak::upgrade) {
            Some(shared) => shared,
            None => {
                let shared = Arc::new(Shared {
                    project: Project::open(folder)?,
                    running: AtomicUsize::new(0),
                });
                open.insert(named, Arc::downgrade(&shared));
                shared
            }
        };
        Ok(Self {
            shared,
            folder: folder.to_path_buf(),
        })
    }

    /// A recording into `project`, for `folder`.
    #[must_use]
    pub fn of(project: Project, folder: PathBuf) -> Self {
        Self {
            shared: Arc::new(Shared {
                project,
                running: AtomicUsize::new(0),
            }),
            folder,
        }
    }

    #[must_use]
    pub fn project(&self) -> &Project {
        &self.shared.project
    }

    /// Off the async threads, since git and the files block (R2.1).
    async fn blocking(&self, what: impl FnOnce(&Self) -> Result<(), Error> + Send + 'static) {
        let me = self.clone();
        let done = tokio::task::spawn_blocking(move || what(&me)).await;
        if let Ok(Err(error)) = done {
            vivianne_core::debuglog::log("edits", error.to_string());
        }
    }

    fn paths(&self, paths: &[String]) -> Vec<PathBuf> {
        paths.iter().map(|path| self.folder.join(path)).collect()
    }

    /// How a change nobody was seen to make is put down while this agent runs.
    fn found(&self, origin: &Origin) -> (Source, Origin) {
        if self.shared.running.load(Ordering::SeqCst) > 1 {
            (Source::Unclear, Origin::default())
        } else {
            (Source::Run, origin.clone())
        }
    }

    /// A run begins: what has changed since the last look was not this run's doing.
    pub async fn begin(&self) -> Running {
        let others = self.shared.running.load(Ordering::SeqCst) > 0;
        self.blocking(move |me| {
            let source = if others {
                Source::Unclear
            } else {
                Source::Outside
            };
            me.project().sweep(source, Origin::default()).map(drop)
        })
        .await;
        self.shared.running.fetch_add(1, Ordering::SeqCst);
        Running(self.shared.clone())
    }

    /// Before a file tool changes `paths`.
    pub async fn before(&self, paths: &[String]) {
        let paths = self.paths(paths);
        self.blocking(move |me| {
            for path in paths {
                me.project().before(&path)?;
            }
            Ok(())
        })
        .await;
    }

    /// After a file tool changed `paths`.
    pub async fn after(&self, paths: &[String], origin: &Origin) {
        let (paths, origin) = (self.paths(paths), origin.clone());
        self.blocking(move |me| {
            for path in paths {
                me.project().observe(&path, Source::Tool, origin.clone())?;
            }
            Ok(())
        })
        .await;
    }

    /// Finds what changed without a file tool: after a command, and at a run's end.
    pub async fn sweep(&self, origin: &Origin) {
        let (source, origin) = self.found(origin);
        self.blocking(move |me| me.project().sweep(source, origin).map(drop))
            .await;
    }
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
