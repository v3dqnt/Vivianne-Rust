//! Recording from the agent loop, one [`Turn`] for each run: what is looked at around each tool call and at the
//! run's two ends, who it is put down to, and how an agent's subagents record into the same history. Failures are
//! logged and never fail a run.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use serde_json::Value;
use vivianne_core::{Message, Mode};

use super::attribution::Seen;
use super::project::Project;
use super::runs::{self, Marker};
use super::store::{Error, Origin};
use crate::Agent;

/// Tools whose changes are wider than the paths they name.
const CHANGES_MORE: [&str; 1] = ["lsp_edit"];
/// The longest first line of a message kept with its changes.
const PROMPT_MOST: usize = 120;

/// One project's history as every recorder of it in this process shares it.
struct Shared {
    folder: PathBuf,
    /// Opened the first time it is needed, which is off the async threads; `None` when it never can be.
    project: OnceLock<Option<Project>>,
}

static OPEN: Mutex<Option<HashMap<String, Weak<Shared>>>> = Mutex::new(None);

/// What an agent records its changes with.
#[derive(Clone)]
pub struct Recording {
    shared: Arc<Shared>,
    /// The folder a tool's relative paths are from.
    folder: PathBuf,
    /// The turn this is part of, for the recording of an agent started within another's turn.
    within: Option<Within>,
}

/// Another agent's turn: what changes are put down to, and the owner its markers share.
#[derive(Clone)]
struct Within {
    origin: Origin,
    owner: String,
}

impl std::fmt::Debug for Recording {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recording")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

/// A run that is working; dropping it says it is over. Without a history there is nothing to mark.
struct Running {
    _marker: Option<Marker>,
}

tokio::task_local! {
    static CURRENT: Recording;
}

/// For an agent being built inside a tool call (a subagent): the recording that puts its changes down to the message
/// that started it. `None` when the calling agent does not record.
#[must_use]
pub(crate) fn current() -> Option<Recording> {
    CURRENT.try_with(Clone::clone).ok()
}

/// One run's recording. Make it with [`Recording::turn`], wrap every tool call in [`Turn::around`], and
/// [`Turn::finish`] it; one that is dropped unfinished finishes on a thread of its own.
pub(crate) struct Turn {
    recording: Recording,
    within: Within,
    /// Held while the run works, a subagent's too: it can outlive the turn that started it.
    running: Mutex<Option<Running>>,
    /// The look for what the last command changed, going on while the model reads the answer.
    looking: tokio::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl std::fmt::Debug for Turn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Turn")
            .field("recording", &self.recording)
            .finish_non_exhaustive()
    }
}

impl Turn {
    /// Runs one tool call, recording what it changes. `args` are the ones the tool is given, so that a relative path
    /// in them means the same file here.
    pub async fn around<F: Future>(&self, tool: &str, args: &Value, work: F) -> F::Output {
        let edited = crate::changes::edited_paths(tool, args);
        let changes =
            !edited.is_empty() || Mode::Ask.needs_approval(tool) || CHANGES_MORE.contains(&tool);
        if changes {
            // What the last command did is written down before anything else changes. A tool that only reads need not
            // wait for that.
            self.looked().await;
        }
        self.recording.before(&edited).await;
        let mut child = self.recording.clone();
        child.within = Some(self.within.clone());
        let done = CURRENT.scope(child, work).await;
        if !edited.is_empty() {
            self.recording.after(&edited, &self.within.origin).await;
        }
        // A command, or a tool that changes more than it names (a rename in every file that uses a symbol).
        if (edited.is_empty() && Mode::Ask.needs_approval(tool)) || CHANGES_MORE.contains(&tool) {
            // The model does not wait for this: in a large project it takes longer than most commands.
            let (recording, origin) = (self.recording.clone(), self.within.origin.clone());
            *self.looking.lock().await =
                Some(tokio::spawn(async move { recording.sweep(&origin).await }));
        }
        done
    }

    /// Waits for the look the last command started, if it is still going on.
    async fn looked(&self) {
        if let Some(looking) = self.looking.lock().await.take() {
            let _ = looking.await;
        }
    }

    fn end(&self) -> Option<Running> {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// The run is over: what it changed and no tool call showed is taken in.
    pub async fn finish(&self) {
        self.looked().await;
        if let Some(running) = self.end() {
            self.recording.sweep(&self.within.origin).await;
            drop(running);
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let Some(running) = self.end() else {
            return;
        };
        // The run was dropped part way. What it changed is still its own.
        let (recording, origin) = (self.recording.clone(), self.within.origin.clone());
        std::thread::spawn(move || {
            if let Some(project) = recording.project()
                && let Err(error) = project.sweep(Seen::DuringRun, &origin)
            {
                vivianne_core::debuglog::log("edits", error.to_string());
            }
            drop(running);
        });
    }
}

/// Whether opening would fail the same way again. A file or disk error, such as a held file, may pass.
fn lasting(error: &Error) -> bool {
    !matches!(error, Error::Io(_))
}

/// What caused the changes of the turn that answers `history`.
pub(super) fn origin_of(thread: Option<String>, history: &[Message]) -> Origin {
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
        let named = folder.display().to_string();
        let shared = open.get(&named).and_then(Weak::upgrade).unwrap_or_else(|| {
            let shared = Arc::new(Shared {
                folder: folder.to_path_buf(),
                project: OnceLock::new(),
            });
            open.insert(named, Arc::downgrade(&shared));
            shared
        });
        Self {
            shared,
            folder: folder.to_path_buf(),
            within: None,
        }
    }

    /// Whether it is settled that this folder has no history.
    pub(super) fn never(&self) -> bool {
        matches!(self.shared.project.get(), Some(None))
    }

    /// A recording into `project`, for `folder`.
    #[cfg(test)]
    pub(crate) fn of(project: Project, folder: PathBuf) -> Self {
        Self {
            shared: Arc::new(Shared {
                folder: folder.clone(),
                project: OnceLock::from(Some(project)),
            }),
            folder,
            within: None,
        }
    }

    /// Begins recording the run that answers `history` in `thread`. Within another agent's turn it records into
    /// that one's message.
    pub(crate) async fn turn(&self, thread: Option<String>, history: &[Message]) -> Turn {
        let (within, running) = if let Some(within) = &self.within {
            (within.clone(), self.join(within.owner.clone()).await)
        } else {
            let within = Within {
                origin: origin_of(thread, history),
                owner: runs::owner(),
            };
            let running = self.begin_as(within.owner.clone()).await;
            (within, running)
        };
        Turn {
            recording: self.clone(),
            within,
            running: Mutex::new(Some(running)),
            looking: tokio::sync::Mutex::default(),
        }
    }

    /// The folder this records in.
    #[must_use]
    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether a turn of any process is working in the folder now. Blocks.
    #[cfg(test)]
    fn is_running(&self) -> bool {
        self.project()
            .and_then(|project| project.turns().ok())
            .is_some_and(|turns| turns > 0)
    }

    /// The project's history, opened on first use; `None` while it cannot be. Blocks.
    #[must_use]
    pub(crate) fn project(&self) -> Option<&Project> {
        if self.shared.project.get().is_none() {
            let opened = match Project::open(&self.shared.folder) {
                Ok(project) => Some(project),
                Err(error) => {
                    vivianne_core::debuglog::log("edits", error.to_string());
                    if !lasting(&error) {
                        return None;
                    }
                    None
                }
            };
            drop(self.shared.project.set(opened));
        }
        self.shared.project.get().and_then(Option::as_ref)
    }

    /// Off the async threads, since git and the files block (R2.1).
    async fn blocking<T: Send + 'static>(
        &self,
        what: impl FnOnce(&Project) -> Result<T, Error> + Send + 'static,
    ) -> Option<T> {
        let me = self.clone();
        let done = tokio::task::spawn_blocking(move || me.project().map(what)).await;
        match done.ok().flatten()? {
            Ok(made) => Some(made),
            Err(error) => {
                vivianne_core::debuglog::log("edits", error.to_string());
                None
            }
        }
    }

    fn paths(&self, paths: &[String]) -> Vec<PathBuf> {
        paths.iter().map(|path| self.folder.join(path)).collect()
    }

    /// A run begins: what has changed since the last look was not this run's doing.
    async fn begin_as(&self, owner: String) -> Running {
        let running = self.join(owner).await;
        self.blocking(|project| project.sweep(Seen::RunStart, &Origin::default()).map(drop))
            .await;
        running
    }

    /// Marks a turn as working. A subagent's counts with the one that started it.
    async fn join(&self, owner: String) -> Running {
        let marker = self.blocking(move |project| project.mark(&owner)).await;
        Running { _marker: marker }
    }

    #[cfg(test)]
    async fn begin(&self) -> Running {
        self.begin_as(runs::owner()).await
    }

    /// Before a file tool changes `paths`.
    async fn before(&self, paths: &[String]) {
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
    async fn after(&self, paths: &[String], origin: &Origin) {
        let (paths, origin) = (self.paths(paths), origin.clone());
        self.blocking(move |project| {
            for path in paths {
                project.observe(&path, Seen::Tool, &origin)?;
            }
            Ok(())
        })
        .await;
    }

    /// Finds what changed without a file tool: after a command, and at a run's end.
    async fn sweep(&self, origin: &Origin) {
        let origin = origin.clone();
        self.blocking(move |project| project.sweep(Seen::DuringRun, &origin).map(drop))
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
