//! One project's history: which files may be recorded, what they held before, and the rule for what counts as a
//! change. Everything here blocks (files and `git`); callers run it off their async threads.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

use moka::sync::Cache;
use sha2::{Digest as _, Sha256};

use crate::ledger::now_ms;

use super::attribution::{Seen, Verdict, verdict};
use super::git;
use super::guard::{readable, too_broad, walk};
use super::runs::{self, Marker};
use super::store::{Content, Entry, Error, Limits, Origin, Source, Store};

/// The most changes one sweep records; the next carries on. It bounds what is written, not what is read: every changed
/// and known file is still read each time.
const SWEEP_MOST: usize = 500;

/// A file written this recently may be written again with the same size and time, so its stat says nothing yet.
const UNSETTLED: Duration = Duration::from_secs(2);
/// Beside the log of a folder without git: every file in it has been noted, so one unknown is a new one.
const NOTED: &str = "noted";

/// Files whose last-read stat is kept at once.
const STATS_KEPT: u64 = 200_000;

/// What git printed when it succeeded.
fn git(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let (code, out) = git::run(dir, args, None)?;
    (code == 0).then_some(out)
}

fn git_path(dir: &Path, args: &[&str]) -> Option<PathBuf> {
    let text = String::from_utf8(git(dir, args)?).ok()?;
    let path = PathBuf::from(text.trim());
    let path = if path.is_absolute() {
        path
    } else {
        dir.join(path)
    };
    std::fs::canonicalize(path).ok()
}

/// What names the history of `folder`: its repository's shared git folder, so a repository and its worktrees have one,
/// or the folder itself outside a repository.
#[must_use]
pub fn key_of(folder: &Path) -> String {
    let named = git_path(folder, &["rev-parse", "--git-common-dir"])
        .or_else(|| std::fs::canonicalize(folder).ok())
        .unwrap_or_else(|| folder.to_path_buf());
    let digest = Sha256::digest(named.to_string_lossy().as_bytes());
    digest.iter().take(16).fold(String::new(), |mut hex, byte| {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

/// The real path, also of a file that is not there (yet, or any more).
fn real(path: &Path) -> Option<PathBuf> {
    if let Ok(found) = std::fs::canonicalize(path) {
        return Some(found);
    }
    let parent = path.parent()?;
    Some(real(parent)?.join(path.file_name()?))
}

pub struct Project {
    /// The working folder's top, canonical.
    root: PathBuf,
    repository: bool,
    store: Store,
    /// Folders nothing is read from: the history, and the person's Vivianne folder.
    never: Vec<PathBuf>,
    sweep_most: usize,
    /// Each file's size and time when it was last read, so one that has not changed is not read again. Bounded: a
    /// file past the limit is read once more, which only costs time.
    stats: Cache<String, (u64, SystemTime)>,
    /// Without git, whether every file has been noted. Until then one the history does not know may have been there
    /// all along.
    all_noted: bool,
}

impl std::fmt::Debug for Project {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Project")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl Project {
    /// The history of the project `folder` is in, under the person's Vivianne folder.
    ///
    /// # Errors
    /// The history cannot be used, or is a newer build's.
    pub fn open(folder: &Path) -> Result<Self, Error> {
        let dir = vivianne_ai::paths::viv_home_path(&["agent", "edit-history", &key_of(folder)]);
        Self::open_at(folder, dir, Limits::default())
    }

    /// As [`Self::open`], keeping the history in `history`.
    ///
    /// # Errors
    /// As [`Self::open`]; also for a folder too broad to record, and a repository git will not describe.
    pub fn open_at(folder: &Path, history: PathBuf, limits: Limits) -> Result<Self, Error> {
        let top = git_path(folder, &["rev-parse", "--show-toplevel"]);
        let repository = top.is_some();
        let root = if let Some(top) = top {
            top
        } else {
            let root = std::fs::canonicalize(folder)?;
            // Without git's answer there are no ignore rules, and a repository has secrets it ignores.
            if root.ancestors().any(|dir| dir.join(".git").exists()) {
                return Err(Error::Refused("git would not describe the repository"));
            }
            root
        };
        let home = std::env::home_dir().and_then(|home| std::fs::canonicalize(home).ok());
        if too_broad(&root, home.as_deref()) {
            return Err(Error::Refused("the folder holds too much of this computer"));
        }
        let store = Store::open(history.clone(), limits)?;
        let never = [history, vivianne_ai::paths::viv_home_path(&[])]
            .into_iter()
            .filter_map(|folder| std::fs::canonicalize(folder).ok())
            // One that holds the project, rather than lies in it, says nothing about the project's files.
            .filter(|folder| !root.starts_with(folder))
            .collect();
        let project = Self {
            root,
            repository,
            store,
            never,
            sweep_most: SWEEP_MOST,
            stats: Cache::new(STATS_KEPT),
            all_noted: false,
        };
        let mut project = project;
        if project.repository {
            // What is already uncommitted when a history starts was changed before it: noted, not recorded.
            if project.store.is_new() {
                project.note_unknown(project.candidates())?;
            }
        } else {
            // Without a commit to compare with, every file is noted. Done again until it has finished once.
            let marker = project.store.dir().join(NOTED);
            project.all_noted = marker.exists();
            if !project.all_noted
                && let Some(names) = walk(&project.root)
                && project.note_unknown(names)?
            {
                std::fs::write(marker, "")?;
                project.all_noted = true;
            }
        }
        Ok(project)
    }

    /// Notes what each of `names` holds, unless something is known of it. `false` when one could not be read.
    fn note_unknown(&self, names: Vec<String>) -> Result<bool, Error> {
        let mut all = true;
        for name in self.readable(names) {
            if self.store.last(&name)?.is_some() {
                continue;
            }
            match self.now(&name) {
                Ok(Some(now)) => self.store.seen(&name, now)?,
                Ok(None) => {}
                Err(error) => {
                    all = false;
                    vivianne_core::debuglog::log("edits", format!("{name}: {error}"));
                }
            }
        }
        Ok(all)
    }

    fn readable(&self, names: Vec<String>) -> Vec<String> {
        readable(&self.root, self.repository, &self.never, names)
    }

    /// The files to ask about: those git calls changed or new, or without git all of a folder small enough to walk.
    fn candidates(&self) -> Vec<String> {
        if !self.repository {
            return walk(&self.root).unwrap_or_default();
        }
        let said = git(
            &self.root,
            &[
                "status",
                "--porcelain",
                "-z",
                "--no-renames",
                "--untracked-files=all",
            ],
        )
        .unwrap_or_default();
        said.split(|b| *b == 0)
            .filter_map(|line| line.get(3..))
            .filter_map(|name| std::str::from_utf8(name).ok())
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// Every entry, oldest first.
    ///
    /// # Errors
    /// The log cannot be read.
    #[cfg(test)]
    pub fn entries(&self) -> Result<Vec<Entry>, Error> {
        self.store.entries()
    }

    pub(super) fn with_entries<T>(&self, look: impl FnOnce(&[Entry]) -> T) -> Result<T, Error> {
        self.store.with_entries(look)
    }

    pub(super) fn newest(&self) -> Result<u64, Error> {
        self.store.newest()
    }

    /// The working folder's top, canonical.
    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    /// Keeps `bytes` in the history and says what they are, for comparing a file with what was recorded.
    pub(super) fn keep(&self, bytes: &[u8]) -> Result<Content, Error> {
        self.store.put(bytes)
    }

    /// Records that an undo made `name` hold `after`. Not a thread's: it is put down to no message.
    pub(super) fn record_undo(&self, name: &str, after: Content) -> Result<Option<Entry>, Error> {
        self.store.record(
            name,
            after,
            &Content::Absent,
            Source::Outside,
            Origin::default(),
            now_ms(),
        )
    }

    /// The bytes of a content, while they are still kept.
    #[must_use]
    pub fn read(&self, content: &Content) -> Option<Vec<u8>> {
        self.store.read(content)
    }

    /// Whether anything is known of a file inside the folder at `path`.
    pub(super) fn knows_under(&self, path: &Path) -> bool {
        let Ok(within) = path.strip_prefix(&self.root) else {
            return false;
        };
        let folder = format!("{}/", within.to_string_lossy().replace('\\', "/"));
        self.store
            .known()
            .is_ok_and(|known| known.iter().any(|name| name.starts_with(&folder)))
    }

    /// `path` as the history names it, or `None` when it is not this project's to record.
    #[must_use]
    pub fn name_of(&self, path: &Path) -> Option<String> {
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.root.join(path)
        };
        let real = real(&path)?;
        let within = real.strip_prefix(&self.root).ok()?;
        let mut parts = Vec::new();
        for part in within.components() {
            let Component::Normal(part) = part else {
                return None;
            };
            let part = part.to_str()?;
            parts.push(part);
        }
        if parts.is_empty() {
            return None;
        }
        // The path as it was given must be let through as well as the one it leads to.
        let given = path
            .strip_prefix(&self.root)
            .ok()
            .and_then(|within| within.to_str())
            .map(|within| within.replace('\\', "/"));
        let mut asked = vec![parts.join("/")];
        asked.extend(given.filter(|given| *given != asked[0]));
        let all = asked.len();
        let mut kept = self.readable(asked);
        (kept.len() == all).then(|| kept.swap_remove(0))
    }

    /// What the file holds now; `None` when it is something other than a file.
    fn now(&self, name: &str) -> Result<Option<Content>, Error> {
        let path = self.root.join(name);
        match std::fs::symlink_metadata(&path) {
            Ok(found) if found.is_file() => Ok(Some(self.store.put(&std::fs::read(path)?)?)),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Some(Content::Absent)),
            Err(e) => Err(e.into()),
        }
    }

    /// What the last commit has at `name`, with line ends as a checkout would write them.
    fn committed(&self, name: &str) -> Result<Content, Error> {
        if !self.repository {
            return Ok(Content::Absent);
        }
        match git(
            &self.root,
            &["cat-file", "--filters", &format!("HEAD:{name}")],
        ) {
            Some(bytes) => self.store.put(&bytes),
            None => Ok(Content::Absent),
        }
    }

    /// Whether git calls `name` the same as the last commit.
    fn unchanged_in_git(&self, name: &str) -> bool {
        self.repository
            && git(
                &self.root,
                &["status", "--porcelain", "--untracked-files=all", "--", name],
            )
            .is_some_and(|said| said.is_empty())
    }

    /// The markers of the turns working in this working folder: worktrees share a history, not their files.
    fn runs_dir(&self) -> PathBuf {
        let digest = Sha256::digest(self.root.to_string_lossy().as_bytes());
        let folder = digest.iter().take(8).fold(String::new(), |mut hex, byte| {
            use std::fmt::Write as _;
            let _ = write!(hex, "{byte:02x}");
            hex
        });
        self.store.dir().join("runs").join(folder)
    }

    /// Says a turn owned by `owner` works here, until the answer is dropped.
    pub(super) fn mark(&self, owner: &str) -> Result<Marker, Error> {
        let dir = self.runs_dir();
        Ok(self.store.locked(|| runs::mark(&dir, owner))??)
    }

    /// How many turns, of any process, are working here.
    ///
    /// # Errors
    /// The history cannot be locked.
    pub(super) fn turns(&self) -> Result<usize, Error> {
        let dir = self.runs_dir();
        self.store.locked(|| runs::working(&dir))
    }

    /// `as_committed` is whether git calls the file the same as the last commit, when the caller already knows.
    /// `name` has been let through by [`Self::readable`].
    fn take_in(
        &self,
        name: &str,
        seen: Seen,
        turns: usize,
        origin: &Origin,
        as_committed: Option<bool>,
    ) -> Result<Option<Entry>, Error> {
        // Asked first without git, so a file that is not to be looked at is not read.
        if verdict(seen, turns, false) == Verdict::Leave {
            return Ok(None);
        }
        let stat = std::fs::symlink_metadata(self.root.join(name))
            .ok()
            .and_then(|file| Some((file.len(), file.modified().ok()?)));
        // A tool's own file is always read.
        let unread = !matches!(seen, Seen::Tool | Seen::BeforeTool);
        if unread && stat.is_some() && self.stats.get(name) == stat {
            return Ok(None);
        }
        let made = self.read_in(name, seen, turns, origin, as_committed)?;
        // Kept only once it is taken in, so a failure is tried again. The stat is from before the read: a write
        // since then changes it.
        match stat {
            Some((len, at)) if at.elapsed().is_ok_and(|old| old > UNSETTLED) => {
                self.stats.insert(name.to_owned(), (len, at));
            }
            _ => self.stats.invalidate(name),
        }
        Ok(made)
    }

    fn read_in(
        &self,
        name: &str,
        seen: Seen,
        turns: usize,
        origin: &Origin,
        as_committed: Option<bool>,
    ) -> Result<Option<Entry>, Error> {
        let Some(now) = self.now(name)? else {
            return Ok(None);
        };
        let last = self.store.last(name)?;
        if last.as_ref().is_some_and(|last| last.same_as(&now)) {
            return Ok(None);
        }
        let may_be_old =
            !self.repository && !self.all_noted && last.is_none() && !matches!(seen, Seen::Tool);
        if may_be_old {
            self.store.seen(name, now)?;
            return Ok(None);
        }
        let as_committed =
            seen != Seen::Tool && as_committed.unwrap_or_else(|| self.unchanged_in_git(name));
        let source = match verdict(seen, turns, as_committed) {
            Verdict::Record(source) => source,
            Verdict::Note => {
                self.store.seen(name, now)?;
                return Ok(None);
            }
            Verdict::Leave => return Ok(None),
        };
        // Only what is surely a run's own work carries its message.
        let origin = match source {
            Source::Tool | Source::Run => origin.clone(),
            Source::Unclear | Source::Outside => Origin::default(),
        };
        let before = self.committed(name)?;
        self.store
            .record(name, now, &before, source, origin, now_ms())
    }

    /// Records what `path` holds, when that differs from what was last known of it.
    ///
    /// # Errors
    /// The file or the history cannot be read or written.
    pub(super) fn observe(
        &self,
        path: &Path,
        seen: Seen,
        origin: &Origin,
    ) -> Result<Option<Entry>, Error> {
        match self.name_of(path) {
            Some(name) => self.take_in(&name, seen, self.turns()?, origin, None),
            None => Ok(None),
        }
    }

    /// Called before a tool changes `path`: what is there now was not made by that call. A difference from what was
    /// last known is recorded, and what is there is noted so the call starts from it.
    ///
    /// # Errors
    /// As [`Self::observe`].
    pub(super) fn before(&self, path: &Path) -> Result<Option<Entry>, Error> {
        let Some(name) = self.name_of(path) else {
            return Ok(None);
        };
        let gap = self.take_in(
            &name,
            Seen::BeforeTool,
            self.turns()?,
            &Origin::default(),
            None,
        )?;
        if let Some(now) = self.now(&name)? {
            self.store.seen(&name, now)?;
        }
        Ok(gap)
    }

    /// Takes in every file git calls changed (without git, every file of a folder small enough to walk), and every
    /// file known before that is no longer as it was. For after a shell command, at the end of a run, and when the
    /// app starts.
    ///
    /// # Errors
    /// As [`Self::observe`].
    pub(super) fn sweep(&self, seen: Seen, origin: &Origin) -> Result<Vec<Entry>, Error> {
        let turns = self.turns()?;
        if verdict(seen, turns, false) == Verdict::Leave {
            return Ok(Vec::new());
        }
        let mut names = self.candidates();
        // A file put back by a checkout is no longer listed, and what was last known of it is out of date.
        let listed: HashSet<&str> = names.iter().map(String::as_str).collect();
        let known: Vec<String> = self
            .store
            .known()?
            .into_iter()
            .filter(|name| !listed.contains(name.as_str()))
            .collect();
        let listed: HashSet<String> = names.iter().cloned().collect();
        names.extend(known);
        let mut made = Vec::new();
        for name in self.readable(names) {
            if made.len() >= self.sweep_most {
                vivianne_core::debuglog::log("edits", "a sweep left changes for the next one");
                break;
            }
            // What git does not list is as it has it.
            let as_committed = Some(self.repository && !listed.contains(&name));
            match self.take_in(&name, seen, turns, origin, as_committed) {
                Ok(entry) => made.extend(entry),
                // One file another program holds must not stop the rest.
                Err(error) => vivianne_core::debuglog::log("edits", format!("{name}: {error}")),
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
