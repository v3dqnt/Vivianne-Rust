//! Which turns are working in a folder, as every process sees them. Each holds a locked marker file beside the
//! history for as long as it works, so one that crashed counts for nothing. A turn and the subagents it starts share
//! an owner, and count once.

use std::collections::BTreeSet;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A turn at work. Dropping it says it is over.
pub(super) struct Marker {
    file: Option<File>,
    path: PathBuf,
}

impl Drop for Marker {
    fn drop(&mut self) {
        // Closed first: Windows does not remove an open file.
        if let Some(file) = self.file.take() {
            let _ = file.unlock();
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

/// A name for a turn that no other, in any process, has.
pub(super) fn owner() -> String {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    format!(
        "{}.{}.{since}",
        std::process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    )
}

/// A marker in `dir` for `owner`. The caller holds the history's lock, so no one reads it before it is locked.
pub(super) fn mark(dir: &Path, owner: &str) -> std::io::Result<Marker> {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!(
        "{owner}_{}-{}",
        std::process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    ));
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)?;
    file.lock()?;
    Ok(Marker {
        file: Some(file),
        path,
    })
}

/// How many turns are at work, clearing away the markers of any that ended without saying. The caller holds the
/// history's lock.
pub(super) fn working(dir: &Path) -> usize {
    let Ok(found) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut owners = BTreeSet::new();
    for entry in found.flatten() {
        let path = entry.path();
        let Ok(file) = OpenOptions::new().write(true).open(&path) else {
            continue;
        };
        match file.try_lock() {
            Ok(()) => {
                drop(file);
                let _ = std::fs::remove_file(&path);
            }
            Err(TryLockError::WouldBlock) => {
                let name = entry.file_name().to_string_lossy().into_owned();
                owners.insert(name.split('_').next().unwrap_or_default().to_owned());
            }
            Err(TryLockError::Error(error)) => {
                vivianne_core::debuglog::log("edits", error.to_string());
            }
        }
    }
    owners.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_are_counted_by_owner_while_their_markers_are_held() {
        let dir = std::env::temp_dir().join(format!("viv-edits-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(working(&dir), 0);
        let (one, two) = (owner(), owner());
        let held = mark(&dir, &one).expect("marked");
        let child = mark(&dir, &one).expect("marked");
        let other = mark(&dir, &two).expect("marked");
        assert_eq!(working(&dir), 2);
        drop((held, other));
        assert_eq!(working(&dir), 1, "the subagent still works");
        drop(child);
        assert_eq!(working(&dir), 0);
        // One left behind by a process that died is not held by anyone.
        std::fs::write(dir.join("9.9.9_9-9"), "").expect("written");
        assert_eq!(working(&dir), 0);
        assert!(std::fs::read_dir(&dir).expect("read").next().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
