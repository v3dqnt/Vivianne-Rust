//! Undoing the newest run, and only that run. Going back to an older checkpoint wholesale also reverts everything the
//! person did since, so this touches just the files the run changed, leaves any of them that changed again, and goes
//! on past a file it cannot write.

use std::collections::HashSet;
use std::path::Path;

use super::{Lease, Snapshot, capture, changed_files, list};

/// How an undo went.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Undone {
    pub restored: Vec<String>,
    pub removed: Vec<String>,
    /// Changed again after the run, so left as they are.
    pub kept: Vec<String>,
    /// Could not be written, with why.
    pub failed: Vec<(String, String)>,
    /// Taken first: the folder as it was before this undo.
    pub safety: Option<Snapshot>,
}

/// Writes `content` where `full` is. A program holding the file for a moment (an indexer, a language server) is
/// waited for.
async fn put(full: &Path, content: &[u8]) -> Result<(), String> {
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut last = String::new();
    for _ in 0..5 {
        match vivianne_tools::files::guard::write_atomic_blocking(full, content) {
            Ok(()) => return Ok(()),
            Err(why) => last = why.to_string(),
        }
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    }
    Err(last)
}

/// Undoes the run that began at checkpoint `before`: what differs between it and the next one.
///
/// # Errors
/// There is no such run, or the folder cannot be read. Single files that fail are reported, not an error.
pub async fn undo_run(dir: &Path, scope: &str, before: u32) -> Result<Undone, String> {
    let _lease = Lease::take(dir)?;
    let all = list(dir, scope).await?;
    let start = all
        .iter()
        .position(|s| s.ordinal == before)
        .ok_or_else(|| format!("No checkpoint {before}."))?;
    let (start, end) = (
        &all[start],
        all.get(start + 1)
            .ok_or("That run left no checkpoint to compare with.")?,
    );
    let run = changed_files(dir, &start.commit, &end.commit).await?;
    let safety = capture(dir, scope).await?;
    let since: HashSet<String> = changed_files(dir, &end.commit, &safety.commit)
        .await?
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    let mut done = Undone {
        safety: Some(safety),
        ..Undone::default()
    };
    for (path, status) in run {
        let full = dir.join(&path);
        if since.contains(&path) {
            done.kept.push(path);
        } else if status == 'A' {
            match std::fs::remove_file(&full) {
                Ok(()) => done.removed.push(path),
                Err(why) => done.failed.push((path, why.to_string())),
            }
        } else {
            let body = vivianne_tools::proc::git(true)
                .args(["show", &format!("{}:{}", start.commit, path)])
                .current_dir(dir)
                .output()
                .await;
            match body {
                Ok(out) if out.status.success() => match put(&full, &out.stdout).await {
                    Ok(()) => done.restored.push(path),
                    Err(why) => done.failed.push((path, why)),
                },
                _ => done
                    .failed
                    .push((path, "it could not be read from the checkpoint".to_owned())),
            }
        }
    }
    Ok(done)
}

impl Undone {
    /// What to tell the person.
    #[must_use]
    #[allow(clippy::format_push_string)]
    pub fn said(&self) -> String {
        let mut said = format!(
            "Undid the last run: restored {} files, removed {}.",
            self.restored.len(),
            self.removed.len()
        );
        if !self.kept.is_empty() {
            said.push_str(&format!(
                " Left {} that changed again after it: {}.",
                self.kept.len(),
                self.kept.join(", ")
            ));
        }
        if let Some((path, why)) = self.failed.first() {
            said.push_str(&format!(
                " {} could not be written ({path}: {why}).",
                self.failed.len()
            ));
        }
        said
    }
}

#[cfg(test)]
mod tests {
    use super::super::before_turn;
    use super::*;

    fn run(dir: &Path, args: &[&str]) {
        let out = vivianne_tools::proc::git_std(true)
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn repo() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("viv-undo-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        run(&dir, &["init", "-q", "-b", "main"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        std::fs::write(dir.join("mine.txt"), "mine\n").unwrap();
        std::fs::write(dir.join("gone.txt"), "gone\n").unwrap();
        dir
    }

    fn read(dir: &Path, name: &str) -> Option<String> {
        std::fs::read_to_string(dir.join(name))
            .ok()
            .map(|s| s.replace("\r\n", "\n"))
    }

    #[tokio::test]
    async fn only_the_run_is_undone_and_work_done_around_it_is_left_alone() {
        let dir = repo();
        let at = dir.to_str().unwrap();
        // An earlier run left a checkpoint; then the person worked, long before the next run.
        before_turn(at, "t").await;
        std::fs::write(dir.join("mine.txt"), "my later work\n").unwrap();
        before_turn(at, "t").await;
        // The run: changes one file, deletes one, creates two.
        std::fs::write(dir.join("a.txt"), "two\n").unwrap();
        std::fs::remove_file(dir.join("gone.txt")).unwrap();
        std::fs::write(dir.join("made.txt"), "made\n").unwrap();
        std::fs::write(dir.join("touched.txt"), "made too\n").unwrap();
        capture(&dir, "t").await.unwrap();
        // The person then edits one of the run's files.
        std::fs::write(dir.join("touched.txt"), "I changed this\n").unwrap();
        let all = list(&dir, "t").await.unwrap();
        let done = undo_run(&dir, "t", all[all.len() - 2].ordinal)
            .await
            .unwrap();
        assert_eq!(read(&dir, "a.txt").as_deref(), Some("one\n"));
        assert_eq!(read(&dir, "gone.txt").as_deref(), Some("gone\n"));
        assert_eq!(read(&dir, "made.txt"), None);
        assert_eq!(
            read(&dir, "touched.txt").as_deref(),
            Some("I changed this\n")
        );
        assert_eq!(
            read(&dir, "mine.txt").as_deref(),
            Some("my later work\n"),
            "work before the run is never reverted"
        );
        assert_eq!(done.kept, ["touched.txt"]);
        assert!(
            done.failed.is_empty() && done.said().contains("Left 1"),
            "{}",
            done.said()
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
