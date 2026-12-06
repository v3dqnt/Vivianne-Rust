//! The Changes page: the agent's edit moments and the repository's commits as one Timeline, the working tree, and the
//! moves on it. An interface keeps one [`History`] per folder, asks it to look again on a timer while the page shows,
//! and draws [`History::view`] when something changed.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use vivianne_runtime::edits::{Moment, Recording};
use vivianne_runtime::ledger::now_ms;
use vivianne_tools::git::commits::CommitStat;
use vivianne_tools::git::worktree::{self, WorkFile};
use vivianne_tools::git::{self, Commit};

pub mod diff;
pub mod groups;
pub mod moves;
pub mod repo;
pub mod timeline;
mod view;

pub use moves::Move;
pub use view::{CommitRow, File, MomentRow, PullRow, Row, Work};

/// The most moments listed, newest first.
pub const MOMENTS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub rows: Vec<Row>,
    pub work: Vec<Work>,
    /// Why the working tree could not be read.
    pub work_error: Option<String>,
    /// Why the edit history cannot be read.
    pub unreadable: Option<String>,
    /// The history has been read and holds nothing yet.
    pub no_moments: bool,
    /// The repository has been read and has no commits, or the folder is not one.
    pub no_commits: bool,
    pub github: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "of", rename_all = "camelCase")]
pub enum Ask {
    Moment { moment: u64, path: String },
    Commit { hash: String, path: String },
    Work { path: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Question {
    pub title: String,
    pub detail: String,
    /// The paths to discard when the answer is yes.
    pub paths: Vec<String>,
}

#[derive(Default)]
struct Held {
    moments: Vec<Moment>,
    upto: Option<u64>,
    unreadable: Option<String>,
    git_read: bool,
    commits: Vec<Commit>,
    stats: HashMap<String, CommitStat>,
    branches: HashMap<String, Vec<String>>,
    work: Vec<WorkFile>,
    work_error: Option<String>,
    github: repo::Github,
}

pub struct History {
    root: String,
    recording: Recording,
    held: Mutex<Held>,
}

impl std::fmt::Debug for History {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("History")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl History {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.display().to_string(),
            recording: Recording::for_folder(root),
            held: Mutex::default(),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Looks at the history and the repository again. Whether anything changed.
    pub async fn refresh(&self) -> bool {
        let (upto, stats, branches, github) = {
            let held = self.held();
            (
                held.upto,
                held.stats.clone(),
                held.branches.clone(),
                held.github.clone(),
            )
        };
        let recording = self.recording.clone();
        let moments = tokio::task::spawn_blocking(move || recording.moments_since(upto, MOMENTS))
            .await
            .unwrap_or_else(|error| Err(error.to_string()));
        let loaded = repo::load(self.root.clone(), stats, branches, github).await;
        let mut held = self.held();
        let mut changed = false;
        match moments {
            Ok(None) => {}
            Ok(Some(timeline)) => {
                held.upto = Some(timeline.upto);
                held.moments = timeline.moments;
                held.unreadable = None;
                changed = true;
            }
            Err(error) => {
                changed = held.unreadable.as_ref() != Some(&error);
                held.unreadable = Some(error);
            }
        }
        let (work, error) = match loaded.work {
            Ok(work) => (work, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        changed |= !held.git_read
            || held.commits != loaded.commits
            || held.stats != loaded.stats
            || held.branches != loaded.branches
            || held.work != work
            || held.work_error != error
            || held.github != loaded.github;
        held.git_read = true;
        (held.commits, held.stats, held.branches) = (loaded.commits, loaded.stats, loaded.branches);
        (held.work, held.work_error, held.github) = (work, error, loaded.github);
        changed
    }

    /// What was found at the last look.
    #[must_use]
    pub fn view(&self) -> View {
        let held = self.held();
        View {
            rows: view::rows(
                &held.moments,
                &held.commits,
                &held.stats,
                &held.branches,
                now_ms(),
            ),
            work: held.work.iter().map(view::work).collect(),
            work_error: held.work_error.clone(),
            unreadable: held.unreadable.clone(),
            no_moments: held.upto.is_some() && held.moments.is_empty(),
            no_commits: held.git_read && held.commits.is_empty(),
            github: held.github.url().map(str::to_owned),
        }
    }

    /// # Errors
    /// What git said.
    pub async fn commit_files(&self, hash: &str) -> Result<Vec<File>, String> {
        Ok(git::commits::commit_files(&self.root, hash)
            .await?
            .iter()
            .map(view::commit_file)
            .collect())
    }

    fn pick(&self, ask: Ask) -> Result<diff::Pick, String> {
        let held = self.held();
        Ok(match ask {
            Ask::Moment { moment, path } => diff::Pick::Moment(
                held.moments
                    .iter()
                    .find(|m| m.id == moment)
                    .and_then(|m| m.files.iter().find(|f| f.path == path))
                    .cloned()
                    .ok_or("That change is no longer listed.")?,
            ),
            Ask::Commit { hash, path } => diff::Pick::Commit { hash, path },
            Ask::Work { path } => {
                let staged = held
                    .work
                    .iter()
                    .find(|f| f.path == path)
                    .is_some_and(|f| f.staged && !f.unstaged);
                diff::Pick::Work { path, staged }
            }
        })
    }

    /// The picked file's diff.
    ///
    /// # Errors
    /// Why there is none, in words.
    pub async fn diff(&self, ask: Ask) -> Result<String, String> {
        let pick = self.pick(ask)?;
        let empty = diff::nothing_to_draw(&pick);
        let patch = diff::read(self.recording.clone(), self.root.clone(), pick).await?;
        if patch.trim().is_empty() {
            Err(empty.to_owned())
        } else {
            Ok(patch)
        }
    }

    fn files(&self, paths: &[String]) -> Vec<WorkFile> {
        self.held()
            .work
            .iter()
            .filter(|f| paths.contains(&f.path))
            .cloned()
            .collect()
    }

    /// What to ask before discarding these files.
    #[must_use]
    pub fn discard_question(&self, paths: &[String]) -> Question {
        let files = self.files(paths);
        let files: Vec<&WorkFile> = files.iter().collect();
        Question {
            title: moves::discard_title(&files),
            detail: moves::discard_detail(&files),
            paths: moves::paths_of(&files),
        }
    }

    /// Stages, unstages or discards the listed files. Discarding is only for after the question was answered yes.
    ///
    /// # Errors
    /// No such file listed, or what git said.
    pub async fn work_move(&self, kind: Move, paths: &[String]) -> Result<(), String> {
        let files = self.files(paths);
        let files: Vec<&WorkFile> = files.iter().collect();
        if files.is_empty() {
            return Err("Those files have no changes.".to_owned());
        }
        moves::run(&self.root, kind, &moves::paths_of(&files)).await
    }

    /// # Errors
    /// An empty message, or what git said.
    pub async fn commit(&self, message: &str) -> Result<(), String> {
        let staged_only = worktree::any_staged(&self.held().work);
        moves::commit(&self.root, staged_only, message).await
    }
}
