//! One project's history: which files may be recorded, what they held before, and the rule for what counts as a
//! change. Everything here blocks (files and `git`); callers run it off their async threads.

use std::path::{Component, Path, PathBuf};

use sha2::{Digest as _, Sha256};

use super::store::{Content, Entry, Error, Limits, Origin, Source, Store};

/// Folders never recorded outside a repository, where there are no ignore rules to ask.
const SKIPPED: [&str; 3] = [".git", "target", "node_modules"];
/// The most files one sweep records, so a generated tree that is not ignored cannot stall a run.
const SWEEP_MOST: usize = 500;

/// What git printed when it succeeded.
fn git(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = vivianne_tools::proc::quiet_std("git")
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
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
}

impl std::fmt::Debug for Project {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Project")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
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
    /// As [`Self::open`].
    pub fn open_at(folder: &Path, history: PathBuf, limits: Limits) -> Result<Self, Error> {
        let top = git_path(folder, &["rev-parse", "--show-toplevel"]);
        let repository = top.is_some();
        let root = match top {
            Some(top) => top,
            None => std::fs::canonicalize(folder)?,
        };
        let project = Self {
            root,
            repository,
            store: Store::open(history, limits)?,
        };
        // What is already uncommitted when a history starts was changed before it: noted, not recorded.
        if project.store.is_new() {
            for name in project.changed_in_git() {
                if let Some(now) = project.now(&name)? {
                    project.store.seen(&name, now)?;
                }
            }
        }
        Ok(project)
    }

    /// The files git calls changed or new, never ignored ones.
    fn changed_in_git(&self) -> Vec<String> {
        if !self.repository {
            return Vec::new();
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
        let mut names: Vec<String> = said
            .split(|b| *b == 0)
            .filter_map(|line| line.get(3..))
            .filter_map(|name| std::str::from_utf8(name).ok())
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        names.truncate(SWEEP_MOST);
        names
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every entry, oldest first.
    ///
    /// # Errors
    /// The log cannot be read.
    pub fn entries(&self) -> Result<Vec<Entry>, Error> {
        self.store.entries()
    }

    /// The bytes of a content, while they are still kept.
    #[must_use]
    pub fn read(&self, content: &Content) -> Option<Vec<u8>> {
        self.store.read(content)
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
            if part == ".git" || (!self.repository && SKIPPED.contains(&part)) {
                return None;
            }
            parts.push(part);
        }
        if parts.is_empty() {
            return None;
        }
        let name = parts.join("/");
        // An ignored file is never read: it may hold a secret.
        let ignored =
            self.repository && git(&self.root, &["check-ignore", "-q", "--", &name]).is_some();
        (!ignored).then_some(name)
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

    fn take_in(&self, name: &str, source: Source, origin: Origin) -> Result<Option<Entry>, Error> {
        let Some(now) = self.now(name)? else {
            return Ok(None);
        };
        if self
            .store
            .last(name)?
            .is_some_and(|last| last.same_as(&now))
        {
            return Ok(None);
        }
        // A checkout, pull or rebase leaves files as git has them: that is not editing. A tool's call is.
        if source != Source::Tool && self.unchanged_in_git(name) {
            self.store.seen(name, now)?;
            return Ok(None);
        }
        let before = self.committed(name)?;
        self.store
            .record(name, now, &before, source, origin, now_ms())
    }

    /// Records what `path` holds, when that differs from what was last known of it.
    ///
    /// # Errors
    /// The file or the history cannot be read or written.
    pub fn observe(
        &self,
        path: &Path,
        source: Source,
        origin: Origin,
    ) -> Result<Option<Entry>, Error> {
        match self.name_of(path) {
            Some(name) => self.take_in(&name, source, origin),
            None => Ok(None),
        }
    }

    /// Called before a tool changes `path`: what is there now was not made by that call. A difference from what was
    /// last known is recorded as made outside, and what is there is noted so the call starts from it.
    ///
    /// # Errors
    /// As [`Self::observe`].
    pub fn before(&self, path: &Path) -> Result<Option<Entry>, Error> {
        let Some(name) = self.name_of(path) else {
            return Ok(None);
        };
        let gap = self.take_in(&name, Source::Outside, Origin::default())?;
        if let Some(now) = self.now(&name)? {
            self.store.seen(&name, now)?;
        }
        Ok(gap)
    }

    /// Takes in every file git calls changed, and every file known before that is no longer as it was. For after a
    /// shell command, at the end of a run, and when the app starts. Outside a repository there is nothing to ask.
    ///
    /// # Errors
    /// As [`Self::observe`].
    pub fn sweep(&self, source: Source, origin: Origin) -> Result<Vec<Entry>, Error> {
        if !self.repository {
            return Ok(Vec::new());
        }
        let mut names = self.changed_in_git();
        // A file put back by a checkout is no longer listed, and what was last known of it is out of date.
        let listed: std::collections::HashSet<&str> = names.iter().map(String::as_str).collect();
        let known: Vec<String> = self
            .store
            .known()?
            .into_iter()
            .filter(|name| !listed.contains(name.as_str()))
            .collect();
        names.extend(known);
        names.truncate(SWEEP_MOST);
        let mut made = Vec::new();
        for name in names {
            made.extend(self.take_in(&name, source, origin.clone())?);
        }
        Ok(made)
    }
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
