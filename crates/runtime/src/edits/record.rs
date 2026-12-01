//! Recording from the agent loop, one [`Turn`] for each run: what is looked at around each tool call and at the
//! run's two ends, who it is put down to, and how an agent's subagents record into the same history. Failures are
//! logged and never fail a run.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use serde_json::Value;
use vivianne_core::{Message, Mode};

use super::project::Project;
use super::store::{Error, Origin, Source};
use crate::Agent;

/// The longest first line of a message kept with its changes.
const PROMPT_MOST: usize = 120;

/// One project's history as every recorder of it in this process shares it, with how many runs are working in it.
struct Shared {
    folder: PathBuf,
    /// Opened the first time it is needed, which is off the async threads.
    project: OnceLock<Project>,
    running: AtomicUsize,
}

static OPEN: Mutex<Option<HashMap<String, Weak<Shared>>>> = Mutex::new(None);

/// What an agent records its changes with.
#[derive(Clone)]
pub struct Recording {
    shared: Arc<Shared>,
    /// The folder a tool's relative paths are from.
    folder: PathBuf,
    /// The turn this is part of, for the recording of an agent started within another's turn.
    within: Option<Origin>,
}

impl std::fmt::Debug for Recording {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recording")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

/// A run that is working; dropping it says it is over.
struct Running(Arc<Shared>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.running.fetch_sub(1, Ordering::SeqCst);
    }
}

tokio::task_local! {
    static CURRENT: Recording;
}

/// For an agent being built inside a tool call (a subagent): the recording that puts its changes down to the message
/// that started it. `None` when the calling agent does not record.
#[must_use]
pub fn current() -> Option<Recording> {
    CURRENT.try_with(Clone::clone).ok()
}

/// One run's recording. Make it with [`Recording::turn`], wrap every tool call in [`Turn::around`], and
/// [`Turn::finish`] it; one that is dropped unfinished finishes on a thread of its own.
pub struct Turn {
    recording: Recording,
    origin: Origin,
    /// Held while the run works. A turn within another's has none: that one looks after the run.
    running: Mutex<Option<Running>>,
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
        self.recording.before(&edited).await;
        let mut child = self.recording.clone();
        child.within = Some(self.origin.clone());
        let done = CURRENT.scope(child, work).await;
        if !edited.is_empty() {
            self.recording.after(&edited, &self.origin).await;
        } else if Mode::Ask.needs_approval(tool) {
            // A command or another tool that changes things without naming what.
            self.recording.sweep(&self.origin).await;
        }
        done
    }

    fn end(&self) -> Option<Running> {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// The run is over: what it changed and no tool call showed is taken in.
    pub async fn finish(&self) {
        if let Some(running) = self.end() {
            self.recording.sweep(&self.origin).await;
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
        let (recording, origin) = (self.recording.clone(), self.origin.clone());
        std::thread::spawn(move || {
            let (source, origin) = recording.found(&origin);
            if let Some(project) = recording.project()
                && let Err(error) = project.sweep(source, origin)
            {
                vivianne_core::debuglog::log("edits", error.to_string());
            }
            drop(running);
        });
    }
}

/// What caused the changes of the turn that answers `history`.
fn origin_of(thread: Option<String>, history: &[Message]) -> Origin {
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
            within: None,
        }
    }

    /// A recording into `project`, for `folder`.
    #[must_use]
    pub fn of(project: Project, folder: PathBuf) -> Self {
        Self {
            shared: Arc::new(Shared {
                folder: folder.clone(),
                project: OnceLock::from(project),
                running: AtomicUsize::new(0),
            }),
            folder,
            within: None,
        }
    }

    /// Begins recording the run that answers `history` in `thread`. Within another agent's turn it records into
    /// that one's message.
    pub async fn turn(&self, thread: Option<String>, history: &[Message]) -> Turn {
        let (origin, running) = match &self.within {
            Some(origin) => (origin.clone(), None),
            None => (origin_of(thread, history), Some(self.begin().await)),
        };
        Turn {
            recording: self.clone(),
            origin,
            running: Mutex::new(running),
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

    /// The project's history, opened on first use; `None` while it cannot be. Blocks.
    #[must_use]
    pub fn project(&self) -> Option<&Project> {
        if self.shared.project.get().is_none() {
            // A failure is not kept: what stopped it, such as a held file, may pass.
            match Project::open(&self.shared.folder) {
                Ok(project) => drop(self.shared.project.set(project)),
                Err(error) => vivianne_core::debuglog::log("edits", error.to_string()),
            }
        }
        self.shared.project.get()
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
    async fn begin(&self) -> Running {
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
                project.observe(&path, Source::Tool, origin.clone())?;
            }
            Ok(())
        })
        .await;
    }

    /// Finds what changed without a file tool: after a command, and at a run's end.
    async fn sweep(&self, origin: &Origin) {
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
