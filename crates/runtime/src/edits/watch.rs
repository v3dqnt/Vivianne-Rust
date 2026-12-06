//! Watching a project folder, so what the person or another program changes is kept too. While an agent here is
//! working the watcher leaves changes to the run, which knows what it did.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use notify::{EventKind, RecursiveMode, Watcher as _};

use super::attribution::Seen;
use super::record::Recording;
use super::store::{Error, Origin};

/// How long a folder must be quiet before what changed in it is read, so a file being saved is read once, whole.
const QUIET: Duration = Duration::from_millis(600);
/// What is pending is read after this long even if the folder never goes quiet, as under a server writing its log.
const LONGEST: Duration = Duration::from_secs(10);
/// More changed paths than this are taken in by asking git once rather than one at a time.
const ONE_BY_ONE: usize = 40;
/// Folders whose events are dropped unread: git's own, and build output that would drown everything else.
pub const NOISY: [&str; 3] = [".git", "target", "node_modules"];

/// Whether an event for `path` under `root` is worth keeping.
fn wanted(root: &Path, path: &Path) -> bool {
    path.strip_prefix(root).is_ok_and(|within| {
        !within.components().any(|part| {
            matches!(part, Component::Normal(name) if NOISY.iter().any(|noisy| name == *noisy))
        })
    })
}

/// Changed paths waiting for the folder to be quiet.
#[derive(Debug, Default)]
struct Pending {
    paths: BTreeSet<PathBuf>,
    first: Option<Instant>,
    last: Option<Instant>,
}

impl Pending {
    fn add(&mut self, path: PathBuf, now: Instant) {
        self.paths.insert(path);
        self.first.get_or_insert(now);
        self.last = Some(now);
    }

    /// The paths, once nothing has been added for [`QUIET`], or the first has waited [`LONGEST`].
    fn ready(&mut self, now: Instant) -> Option<Vec<PathBuf>> {
        let waited = |since: Option<Instant>, long: Duration| {
            since.is_some_and(|since| now.duration_since(since) >= long)
        };
        (waited(self.last, QUIET) || waited(self.first, LONGEST)).then(|| {
            self.first = None;
            self.last = None;
            std::mem::take(&mut self.paths).into_iter().collect()
        })
    }
}

/// A folder being watched. Dropping it stops the watching.
pub struct Watching {
    /// Tells the thread, which holds the watcher, to end.
    stop: Arc<AtomicBool>,
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl std::fmt::Debug for Watching {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watching").finish_non_exhaustive()
    }
}

fn take(recording: &Recording, paths: &[PathBuf]) -> Result<(), Error> {
    let Some(project) = recording.project() else {
        return Ok(());
    };
    // A folder renamed or removed may be all that is reported, so its files are asked after. A file that went, such as
    // an editor's temporary one, is looked at by itself.
    let lost_a_folder = paths
        .iter()
        .any(|path| !path.exists() && project.knows_under(path));
    if paths.len() > ONE_BY_ONE || lost_a_folder {
        project.sweep(Seen::Watched, &Origin::default())?;
        return Ok(());
    }
    for path in paths {
        if let Err(error) = project.observe(path, Seen::Watched, &Origin::default()) {
            vivianne_core::debuglog::log("edits", format!("{}: {error}", path.display()));
        }
    }
    Ok(())
}

fn work(
    recording: &Recording,
    root: &Path,
    events: &Receiver<notify::Result<notify::Event>>,
    stop: &AtomicBool,
) {
    let say = |error: Error| vivianne_core::debuglog::log("edits", error.to_string());
    // What changed while nothing was watching.
    let project = recording.project();
    // A folder that may have no history is not watched at all.
    if recording.never() {
        return;
    }
    if let Some(project) = project
        && let Err(error) = project.sweep(Seen::Watched, &Origin::default())
    {
        say(error);
    }
    let mut pending = Pending::default();
    while !stop.load(Ordering::SeqCst) {
        match events.recv_timeout(QUIET / 2) {
            Ok(Ok(event)) => {
                if !matches!(event.kind, EventKind::Access(_)) {
                    for path in event.paths.into_iter().filter(|path| wanted(root, path)) {
                        pending.add(path, Instant::now());
                    }
                }
            }
            Ok(Err(error)) => vivianne_core::debuglog::log("edits", error.to_string()),
            Err(RecvTimeoutError::Timeout) => {}
            // The watcher is gone.
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if let Some(paths) = pending.ready(Instant::now())
            && let Err(error) = take(recording, &paths)
        {
            say(error);
        }
    }
}

fn watch_until(recording: &Recording, stop: &AtomicBool) -> Result<(), String> {
    let root = std::fs::canonicalize(recording.folder()).map_err(|e| e.to_string())?;
    let (send, events) = channel();
    let mut watcher = notify::recommended_watcher(send).map_err(|e| e.to_string())?;
    watcher
        .watch(&root, RecursiveMode::Recursive)
        .map_err(|e| e.to_string())?;
    work(recording, &root, &events, stop);
    Ok(())
}

impl Recording {
    /// Watches this recording's folder until the answer is dropped. Setting up and the work are done on a thread of
    /// their own, since registering a large tree can take long (R2.1).
    ///
    /// # Errors
    /// The thread cannot be started.
    pub fn watch(&self) -> Result<Watching, String> {
        let recording = self.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::Builder::new()
            .name("viv-edit-watch".to_owned())
            .spawn(move || {
                if let Err(why) = watch_until(&recording, &stopped) {
                    vivianne_core::debuglog::log("edits", why);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Watching { stop })
    }
}

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
