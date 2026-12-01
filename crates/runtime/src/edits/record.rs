//! Recording from the agent loop: what is looked at around each tool call and at a run's two ends, who it is put
//! down to, and how an agent's subagents record into the same history. Failures are logged and never fail a run.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use vivianne_core::Message;

use super::project::Project;
use super::store::{Error, Origin, Source};
use crate::Agent;

/// The longest first line of a message kept with its changes.
const PROMPT_MOST: usize = 120;

/// One project's history as every recorder of it in this process shares it, with how many runs are working in it.
struct Shared {
    folder: PathBuf,
    /// Opened the first time it is needed, which is off the async threads; `None` when it cannot be used.
    project: OnceLock<Option<Project>>,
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
    /// The recording for an agent working in `folder`, under the person's Vivianne folder. Nothing is read until
    /// it is used, so it costs the thread that sets an agent up nothing.
    #[must_use]
    pub fn for_folder(folder: &Path) -> Self {
        let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        let open = open.get_or_insert_with(HashMap::new);
        // One count of runs for each working folder: two worktrees share a history, not their files.
        let named = folder.display().to_string();
        let shared = open.get(&named).and_then(Weak::upgrade).unwrap_or_else(|| {
            let shared = Arc::new(Shared {
                folder: folder.to_path_buf(),
                project: OnceLock::new(),
                running: AtomicUsize::new(0),
            });
            open.insert(named, Arc::downgrade(&shared));
            shared
        });
        Self {
            shared,
            folder: folder.to_path_buf(),
        }
    }

    /// A recording into `project`, for `folder`.
    #[must_use]
    pub fn of(project: Project, folder: PathBuf) -> Self {
        Self {
            shared: Arc::new(Shared {
                folder: folder.clone(),
                project: OnceLock::from(Some(project)),
                running: AtomicUsize::new(0),
            }),
            folder,
        }
    }

    /// The folder this records in.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether an agent of this process is working in the folder now.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.shared.running.load(Ordering::SeqCst) > 0
    }

    /// The project's history, opened on first use. Blocks.
    #[must_use]
    pub fn project(&self) -> Option<&Project> {
        self.shared
            .project
            .get_or_init(|| match Project::open(&self.shared.folder) {
                Ok(project) => Some(project),
                Err(error) => {
                    vivianne_core::debuglog::log("edits", error.to_string());
                    None
                }
            })
            .as_ref()
    }

    /// Off the async threads, since git and the files block (R2.1).
    async fn blocking(&self, what: impl FnOnce(&Project) -> Result<(), Error> + Send + 'static) {
        let me = self.clone();
        let done = tokio::task::spawn_blocking(move || me.project().map_or(Ok(()), what)).await;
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
        self.blocking(move |project| {
            let source = if others {
                Source::Unclear
            } else {
                Source::Outside
            };
            project.sweep(source, Origin::default()).map(drop)
        })
        .await;
        self.shared.running.fetch_add(1, Ordering::SeqCst);
        Running(self.shared.clone())
    }

    /// Before a file tool changes `paths`.
    pub async fn before(&self, paths: &[String]) {
        let paths = self.paths(paths);
        self.blocking(move |project| {
            for path in paths {
                project.before(&path)?;
            }
            Ok(())
        })
        .await;
    }

    /// After a file tool changed `paths`.
    pub async fn after(&self, paths: &[String], origin: &Origin) {
        let (paths, origin) = (self.paths(paths), origin.clone());
        self.blocking(move |project| {
            for path in paths {
                project.observe(&path, Source::Tool, origin.clone())?;
            }
            Ok(())
        })
        .await;
    }

    /// Finds what changed without a file tool: after a command, and at a run's end.
    pub async fn sweep(&self, origin: &Origin) {
        let (source, origin) = self.found(origin);
        self.blocking(move |project| project.sweep(source, origin).map(drop))
            .await;
    }
}

/// `agent` recording into the history of the project `folder` is in.
#[must_use]
pub fn attach(agent: Agent, folder: &Path) -> Agent {
    agent.with_edits(Recording::for_folder(folder))
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
