//! One file's changes, for the Files page: what differs from the last commit, what this branch holds that the main
//! branch does not, and so whether the file is merged.

use std::path::Path;

use crate::proc::quiet;

/// Context large enough that the whole file is shown around a change.
const WHOLE_FILE: &str = "-U100000";
/// Where the main branch is looked for, first found wins.
const MAIN: [&str; 5] = [
    "origin/HEAD",
    "origin/main",
    "origin/master",
    "main",
    "master",
];

/// How far a file's content has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Not in a repository, or ignored by it.
    Untracked,
    /// In the folder and not yet added.
    New,
    /// Changed since the last commit.
    Uncommitted,
    /// Committed here; the main branch does not have it.
    Unmerged,
    /// The main branch has all of it.
    Merged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileState {
    pub standing: Standing,
    /// The main branch it was compared with, when there is one.
    pub main: Option<String>,
    /// A unified diff of the whole file against the last commit; empty when nothing changed.
    pub uncommitted: String,
    /// The same against where this branch left the main one; empty when the main branch has it all.
    pub branch: String,
}

impl FileState {
    fn of(standing: Standing) -> Self {
        Self {
            standing,
            main: None,
            uncommitted: String::new(),
            branch: String::new(),
        }
    }
}

/// What git printed, untrimmed, when it succeeded. Programs a repository's settings name for diffs are not run.
async fn ask(dir: &Path, args: &[&str]) -> Option<String> {
    let out = quiet("git")
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .await
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

async fn diff(dir: &Path, from: &[&str], name: &str) -> String {
    let mut args = vec![
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
    ];
    args.push(WHOLE_FILE);
    args.extend_from_slice(from);
    args.extend(["--", name]);
    ask(dir, &args).await.unwrap_or_default()
}

/// A file git has no diff for yet, as all additions.
fn as_added(file: &Path, name: &str) -> String {
    let Ok(content) = std::fs::read_to_string(file) else {
        return String::new();
    };
    let count = content.lines().count();
    if count == 0 {
        return String::new();
    }
    let body = content.lines().fold(String::new(), |mut body, line| {
        body.push('+');
        body.push_str(line);
        body.push('\n');
        body
    });
    format!(
        "diff --git a/{name} b/{name}\nnew file mode 100644\n--- /dev/null\n+++ b/{name}\n@@ -0,0 +1,{count} @@\n{body}"
    )
}

/// Reads where `file` stands. Anything git will not answer leaves it [`Standing::Untracked`].
pub async fn read(file: &str) -> FileState {
    let file = Path::new(file);
    let (Some(dir), Some(name)) = (file.parent(), file.file_name().and_then(|n| n.to_str())) else {
        return FileState::of(Standing::Untracked);
    };
    if ask(dir, &["rev-parse", "--is-inside-work-tree"])
        .await
        .is_none()
    {
        return FileState::of(Standing::Untracked);
    }
    if ask(dir, &["ls-files", "--error-unmatch", "--", name])
        .await
        .is_none()
    {
        if ask(dir, &["check-ignore", "-q", "--", name])
            .await
            .is_some()
        {
            return FileState::of(Standing::Untracked);
        }
        let added = as_added(file, name);
        return FileState {
            uncommitted: added.clone(),
            branch: added,
            ..FileState::of(Standing::New)
        };
    }
    let uncommitted = diff(dir, &["HEAD"], name).await;
    let mut main = None;
    for candidate in MAIN {
        let found = ask(dir, &["rev-parse", "--verify", "--quiet", candidate]).await;
        if found.is_some() {
            main = Some(candidate.to_owned());
            break;
        }
    }
    let mut branch = uncommitted.clone();
    // Merged is: nothing of this branch's own is missing from the main branch, however it arrived there.
    let mut merged = true;
    if let Some(main) = &main
        && let Some(base) = ask(dir, &["merge-base", main, "HEAD"]).await
    {
        let base = base.trim().to_owned();
        let committed_here = !diff(dir, &[&base, "HEAD"], name).await.is_empty();
        let differs = !diff(dir, &[main, "HEAD"], name).await.is_empty();
        merged = !(committed_here && differs);
        branch = if merged && uncommitted.is_empty() {
            String::new()
        } else {
            diff(dir, &[&base], name).await
        };
    }
    let standing = if !uncommitted.is_empty() {
        Standing::Uncommitted
    } else if merged {
        Standing::Merged
    } else {
        Standing::Unmerged
    };
    FileState {
        standing,
        main,
        uncommitted,
        branch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::git;

    async fn run(dir: &str, args: &[&str]) {
        let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.test"];
        all.extend_from_slice(args);
        git(dir, &all).await.expect("git runs");
    }

    #[tokio::test]
    async fn a_files_standing_follows_it_from_edit_to_commit_to_main() {
        let dir = std::env::temp_dir().join(format!("viv-git-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("made");
        let d = dir.display().to_string();
        let file = dir.join("a.txt");
        let path = file.display().to_string();
        run(&d, &["init", "-q", "-b", "main"]).await;
        std::fs::write(&file, "one\ntwo\n").expect("written");
        assert_eq!(read(&path).await.standing, Standing::New);
        run(&d, &["add", "."]).await;
        run(&d, &["commit", "-qm", "first"]).await;
        let first = read(&path).await;
        assert_eq!(first.standing, Standing::Merged);
        assert_eq!(
            (first.uncommitted.as_str(), first.branch.as_str()),
            ("", "")
        );

        run(&d, &["switch", "-qc", "work"]).await;
        std::fs::write(&file, "one\nTWO\n").expect("written");
        let edited = read(&path).await;
        assert_eq!(edited.standing, Standing::Uncommitted);
        assert!(
            edited.uncommitted.contains("-two\n+TWO"),
            "{}",
            edited.uncommitted
        );
        assert!(edited.branch.contains("+TWO"), "{}", edited.branch);

        run(&d, &["commit", "-qam", "second"]).await;
        let committed = read(&path).await;
        assert_eq!(committed.standing, Standing::Unmerged);
        assert_eq!(committed.uncommitted, "");
        assert!(committed.branch.contains("+TWO"));
        assert_eq!(committed.main.as_deref(), Some("main"));

        // The main branch takes the same change, however it got there.
        run(&d, &["switch", "-q", "main"]).await;
        run(&d, &["merge", "-q", "--squash", "work"]).await;
        run(&d, &["commit", "-qm", "squashed"]).await;
        run(&d, &["switch", "-q", "work"]).await;
        assert_eq!(read(&path).await.standing, Standing::Merged);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn outside_a_repository_there_is_nothing_to_say() {
        let dir = std::env::temp_dir().join(format!("viv-git-none-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("made");
        let file = dir.join("a.txt");
        std::fs::write(&file, "x").expect("written");
        let found = read(&file.display().to_string()).await;
        assert_eq!(found.standing, Standing::Untracked);
        assert_eq!(
            (found.uncommitted.as_str(), found.branch.as_str()),
            ("", "")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
