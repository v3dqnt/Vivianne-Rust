//! The state behind the History page of one folder: the commits read so far with their graph, more of them on asking,
//! a look at whether anything moved, and a search among them.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tokio_util::sync::CancellationToken;

use crate::details::{Details, details};
use crate::graph::{Cell, Lanes};
use crate::log::{Commit, Ref, Scope, commits};
use crate::patch::{Patch, PatchAsk, patch};
use crate::refs::{Listed, Standing, containing, git_dir, standing};
use crate::run::GitError;
use crate::search::Query;

/// The commits read when the page opens, and at the least on every reading after.
pub const FIRST: usize = 200;
/// The commits each later reading adds.
pub const MORE: usize = 2000;

/// One commit as a row: the commit and its part of the graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub commit: Commit,
    pub cell: Cell,
}

/// How much there is to show. The rows stay here, and are handed out as they come into sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Extent {
    /// Goes up when rows already handed out may no longer be right.
    pub version: u64,
    /// Rows to show: all that were read, or the ones a search found.
    pub shown: usize,
    /// Commits read.
    pub loaded: usize,
    /// The oldest commit has been read.
    pub ended: bool,
}

#[derive(Default)]
struct Held {
    scope: Scope,
    rows: Vec<Arc<Row>>,
    lanes: Lanes,
    ended: bool,
    version: u64,
    query: Query,
    /// Which rows the query finds; none while nothing is searched for.
    found: Option<Vec<usize>>,
    git_dir: Option<PathBuf>,
    standing: Option<Standing>,
}

/// Which of `rows` the query finds, counting from `from`; none when nothing is searched for.
fn find(query: &Query, rows: &[Arc<Row>], from: usize) -> Option<Vec<usize>> {
    (!query.is_empty()).then(|| {
        rows.iter()
            .enumerate()
            .filter(|(_, row)| query.finds(&row.commit))
            .map(|(at, _)| at + from)
            .collect()
    })
}

fn laid_out(lanes: &mut Lanes, commits: Vec<Commit>) -> Vec<Arc<Row>> {
    commits
        .into_iter()
        .map(|commit| {
            let cell = lanes.place(&commit.oid, &commit.parents);
            Arc::new(Row { commit, cell })
        })
        .collect()
}

impl Held {
    fn extent(&self) -> Extent {
        Extent {
            version: self.version,
            shown: self.found.as_ref().map_or(self.rows.len(), Vec::len),
            loaded: self.rows.len(),
            ended: self.ended,
        }
    }

    fn row(&self, shown: usize) -> Option<&Arc<Row>> {
        match &self.found {
            Some(found) => self.rows.get(*found.get(shown)?),
            None => self.rows.get(shown),
        }
    }
}

pub struct History {
    root: PathBuf,
    held: Mutex<Held>,
    /// One reading of the list at a time, so two never add the same commits.
    turn: tokio::sync::Mutex<()>,
    /// The commit and the file being read: asking for another gives the last one up.
    looking: Mutex<CancellationToken>,
    diffing: Mutex<CancellationToken>,
    closed: CancellationToken,
}

impl std::fmt::Debug for History {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("History")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl Drop for History {
    fn drop(&mut self) {
        self.closed.cancel();
    }
}

impl History {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            held: Mutex::default(),
            turn: tokio::sync::Mutex::default(),
            looking: Mutex::default(),
            diffing: Mutex::default(),
            closed: CancellationToken::new(),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends what `slot` was reading and gives the token of the next reading.
    fn instead(&self, slot: &Mutex<CancellationToken>) -> CancellationToken {
        let next = self.closed.child_token();
        let last = std::mem::replace(
            &mut *slot.lock().unwrap_or_else(PoisonError::into_inner),
            next.clone(),
        );
        last.cancel();
        next
    }

    /// Puts `commits` in place of what is held. The graph and the search are worked out before the lock is taken, so
    /// the page can go on asking for rows.
    fn replace(&self, commits: Vec<Commit>, asked: usize, scope: Option<Scope>) -> Extent {
        let ended = commits.len() < asked;
        let mut lanes = Lanes::default();
        let rows = laid_out(&mut lanes, commits);
        let query = self.held().query.clone();
        let found = find(&query, &rows, 0);
        let mut held = self.held();
        held.found = if held.query == query {
            found
        } else {
            find(&held.query, &rows, 0)
        };
        held.rows = rows;
        held.lanes = lanes;
        held.ended = ended;
        held.version += 1;
        if let Some(scope) = scope {
            held.scope = scope;
        }
        held.extent()
    }

    /// Reads the first commits of `scope`, in one process.
    pub async fn open(&self, scope: Scope) -> Result<Extent, GitError> {
        let _turn = self.turn.lock().await;
        let read = commits(&self.root, &scope, 0, FIRST, &self.closed).await?;
        Ok(self.replace(read, FIRST, Some(scope)))
    }

    /// Reads older commits. When history moved meanwhile, all of it is read again.
    pub async fn more(&self) -> Result<Extent, GitError> {
        let _turn = self.turn.lock().await;
        let (scope, have, last) = {
            let held = self.held();
            if held.ended {
                return Ok(held.extent());
            }
            let last = held.rows.last().map(|row| row.commit.oid.clone());
            (held.scope.clone(), held.rows.len(), last)
        };
        // The last commit read is asked for again: when it is not where it was, the rest does not follow it.
        let skip = have.saturating_sub(1);
        let mut read = commits(&self.root, &scope, skip, MORE + 1, &self.closed).await?;
        if last.is_some() && read.first().map(|commit| &commit.oid) == last.as_ref() {
            let ended = read.len() < MORE + 1;
            read.remove(0);
            let mut held = self.held();
            let rows = laid_out(&mut held.lanes, read);
            let new = find(&held.query, &rows, have);
            if let (Some(found), Some(new)) = (&mut held.found, new) {
                found.extend(new);
            }
            held.rows.extend(rows);
            held.ended = ended;
            return Ok(held.extent());
        }
        let asked = have + MORE;
        let read = commits(&self.root, &scope, 0, asked, &self.closed).await?;
        Ok(self.replace(read, asked, None))
    }

    /// Looks whether a branch, a tag or what is checked out moved, and reads the commits again if so. One process when
    /// nothing moved; the version says whether the rows changed.
    pub async fn refresh(&self) -> Result<Extent, GitError> {
        let _turn = self.turn.lock().await;
        let known = self.held().git_dir.clone();
        let git_dir = match known {
            Some(known) => known,
            None => git_dir(&self.root, &self.closed).await?,
        };
        let now = standing(&self.root, &git_dir, &self.closed).await?;
        let (scope, asked) = {
            let mut held = self.held();
            held.git_dir = Some(git_dir);
            if held.standing.as_ref() == Some(&now) {
                return Ok(held.extent());
            }
            (held.scope.clone(), held.rows.len().max(FIRST))
        };
        let read = commits(&self.root, &scope, 0, asked, &self.closed).await?;
        let mut held = self.held();
        // Kept only now: a reading that failed is tried again at the next look.
        held.standing = Some(now);
        if read.iter().eq(held.rows.iter().map(|row| &row.commit)) {
            return Ok(held.extent());
        }
        drop(held);
        Ok(self.replace(read, asked, None))
    }

    /// How much there is to show.
    #[must_use]
    pub fn extent(&self) -> Extent {
        self.held().extent()
    }

    /// At most `count` of the rows shown, from `from` on. Nothing is asked of git.
    #[must_use]
    pub fn rows(&self, from: usize, count: usize) -> Vec<Arc<Row>> {
        let held = self.held();
        (from..from.saturating_add(count))
            .map_while(|at| held.row(at).cloned())
            .collect()
    }

    /// Where a commit is among the rows shown.
    #[must_use]
    pub fn place(&self, oid: &str) -> Option<usize> {
        let held = self.held();
        (0..held.extent().shown).find(|at| held.row(*at).is_some_and(|row| row.commit.oid == oid))
    }

    /// Shows only the commits a typed search finds, or all of them for an empty one.
    pub async fn search(&self, typed: &str) -> Extent {
        // Not while rows are being added, and not under the lock the page takes its rows with.
        let _turn = self.turn.lock().await;
        let query = Query::new(typed);
        let rows = self.held().rows.clone();
        let found = find(&query, &rows, 0);
        let mut held = self.held();
        held.query = query;
        held.found = found;
        held.version += 1;
        held.extent()
    }

    /// The branches and tags to pick from, as of the last look.
    #[must_use]
    pub fn listed(&self) -> Vec<Listed> {
        self.held()
            .standing
            .as_ref()
            .map(Standing::listed)
            .unwrap_or_default()
    }

    /// One commit. Asking for another gives this one up.
    pub async fn details(&self, oid: &str, against: usize) -> Result<Details, GitError> {
        let stop = self.instead(&self.looking);
        details(&self.root, oid, against, &stop).await
    }

    /// One file's diff. Asking for another gives this one up.
    pub async fn patch(&self, ask: &PatchAsk) -> Result<Patch, GitError> {
        let stop = self.instead(&self.diffing);
        patch(&self.root, ask, &stop).await
    }

    /// The branches and tags a commit is in.
    pub async fn containing(&self, oid: &str) -> Result<Vec<Ref>, GitError> {
        containing(&self.root, oid, &self.closed).await
    }
}
