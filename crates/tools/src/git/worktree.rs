//! The working tree: what changed and is not committed, with each file's mark and counts, and the three moves on
//! files (stage, unstage, discard) and the commit of what is staged. Paths are relative to the repository's top
//! folder, and a path that would leave it is refused (R4).

use std::path::{Component, Path, PathBuf};

use super::commits::{literal, parse_numstat};
use super::{git, top};

/// One changed file of the working tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkFile {
    pub path: String,
    /// The name before, for a rename.
    pub old_path: Option<String>,
    /// `A` added (a new file counts), `D` deleted, `M` modified, `R` renamed, `U` unmerged (a conflict).
    pub status: char,
    /// Some of it is in the index.
    pub staged: bool,
    /// Some of it is not: a change in the file, or a file git does not know yet.
    pub unstaged: bool,
    /// `None` for a binary or unreadable file, or a conflict.
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

/// The mark of an `XY` pair of `git status`.
fn mark(x: char, y: char) -> char {
    match (x, y) {
        ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D') => 'U',
        ('R' | 'C', _) | (_, 'R' | 'C') => 'R',
        ('?' | 'A', _) => 'A',
        ('D', _) | (_, 'D') => 'D',
        _ => 'M',
    }
}

/// Reads `git status --porcelain=v1 -z`: `XY path\0`, and `XY new\0old\0` for a rename.
#[must_use]
pub fn parse_porcelain(text: &str) -> Vec<WorkFile> {
    let mut tokens = text.split('\0').filter(|t| !t.is_empty());
    let mut files = Vec::new();
    while let Some(entry) = tokens.next() {
        let mut chars = entry.chars();
        let (Some(x), Some(y), Some(' ')) = (chars.next(), chars.next(), chars.next()) else {
            continue;
        };
        let path = chars.as_str().to_owned();
        let old_path = if matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C') {
            tokens.next().map(str::to_owned)
        } else {
            None
        };
        if x == '!' {
            continue;
        }
        files.push(WorkFile {
            path,
            old_path,
            status: mark(x, y),
            // A conflict is neither: nothing can be committed until it is resolved.
            staged: !matches!(x, ' ' | '?') && mark(x, y) != 'U',
            unstaged: y != ' ',
            added: None,
            removed: None,
        });
    }
    files
}

/// The most untracked files whose lines are counted by reading them.
const COUNTED: usize = 50;
/// A larger untracked file is listed without counts.
const COUNT_LIMIT: u64 = 256 * 1024;

/// The working tree's changed files, sorted by path, with their line counts. Empty for a clean tree and for a folder
/// that is not in a repository.
///
/// # Errors
/// What git said, when it could not read the status.
pub async fn work_files(dir: &str) -> Result<Vec<WorkFile>, String> {
    if git(dir, &["rev-parse", "--show-toplevel"]).await.is_err() {
        return Ok(Vec::new());
    }
    let top = top(dir).await;
    let text = git(
        &top,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )
    .await?;
    let mut files = parse_porcelain(&text);
    // A repository with no commit yet has no HEAD to count against: its files are listed without counts.
    let counts = git(&top, &["diff", "HEAD", "--numstat", "-z", "-M"])
        .await
        .map(|text| parse_numstat(&text))
        .unwrap_or_default();
    let mut read = 0;
    for file in &mut files {
        if let Some((_, added, removed)) = counts.iter().find(|(path, _, _)| *path == file.path) {
            (file.added, file.removed) = (*added, *removed);
        } else if file.status == 'A' && read < COUNTED {
            read += 1;
            let lines = lines_of(&Path::new(&top).join(&file.path));
            (file.added, file.removed) = (lines, lines.map(|_| 0));
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

/// The lines of a small text file; `None` for anything else.
fn lines_of(path: &Path) -> Option<u32> {
    if std::fs::metadata(path).ok()?.len() > COUNT_LIMIT {
        return None;
    }
    let text = String::from_utf8(std::fs::read(path).ok()?).ok()?;
    u32::try_from(text.lines().count()).ok()
}

/// `rel` under `top`, or why it is not: the move is refused for an empty path, an absolute one, a `..`, and one that
/// goes through a link out of the repository.
///
/// # Errors
/// A path that is not inside the repository.
pub fn inside(top: &Path, rel: &str) -> Result<PathBuf, String> {
    let refuse = || format!("'{rel}' is not inside the repository.");
    let path = Path::new(rel);
    if rel.trim().is_empty()
        || path.is_absolute()
        || !path
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(refuse());
    }
    let joined = top.join(path);
    // The folder the file is in may be a link to somewhere else.
    if let (Ok(root), Some(parent)) = (top.canonicalize(), joined.parent())
        && let Ok(parent) = parent.canonicalize()
        && !parent.starts_with(&root)
    {
        return Err(refuse());
    }
    Ok(joined)
}

/// Every path checked, the folder to run in, and the paths as git is told them.
async fn checked(dir: &str, files: &[String]) -> Result<(String, Vec<String>), String> {
    if files.is_empty() {
        return Err("No files named.".to_owned());
    }
    let top = top(dir).await;
    for file in files {
        inside(Path::new(&top), file)?;
    }
    Ok((top, files.to_vec()))
}

fn with_paths<'a>(args: &[&'a str], files: &'a [String]) -> Vec<&'a str> {
    let mut all = args.to_vec();
    all.push("--");
    all.extend(files.iter().map(String::as_str));
    all
}

/// Puts the named files in the index.
///
/// # Errors
/// A path outside the repository, or git's own refusal.
pub async fn stage(dir: &str, files: &[String]) -> Result<(), String> {
    let (top, files) = checked(dir, files).await?;
    literal(&top, &with_paths(&["add"], &files))
        .await
        .map(|_| ())
}

/// Takes the named files out of the index; their changes stay in the files.
///
/// # Errors
/// A path outside the repository, or git's own refusal.
pub async fn unstage(dir: &str, files: &[String]) -> Result<(), String> {
    let (top, files) = checked(dir, files).await?;
    if git(&top, &["rev-parse", "--verify", "-q", "HEAD"])
        .await
        .is_ok()
    {
        return literal(&top, &with_paths(&["restore", "--staged"], &files))
            .await
            .map(|_| ());
    }
    // Before the first commit there is no HEAD to restore from.
    literal(&top, &with_paths(&["rm", "--cached", "-r", "-q"], &files))
        .await
        .map(|_| ())
}

/// Throws the named files' changes away, staged or not: a tracked file goes back to the last commit; one git has
/// not committed (new, or only staged) is deleted from disk. Nothing outside the repository is touched, and only
/// the files named.
///
/// # Errors
/// A path outside the repository, or git's own refusal.
pub async fn discard(dir: &str, files: &[String]) -> Result<(), String> {
    let (top, files) = checked(dir, files).await?;
    let known = literal(
        &top,
        &with_paths(&["ls-tree", "-z", "--name-only", "HEAD"], &files),
    )
    .await
    .unwrap_or_default();
    let in_head: Vec<&str> = known.split('\0').filter(|p| !p.is_empty()).collect();
    let (restore, remove): (Vec<String>, Vec<String>) = files
        .into_iter()
        .partition(|file| in_head.contains(&file.as_str()));
    if !restore.is_empty() {
        literal(
            &top,
            &with_paths(
                &["restore", "--source=HEAD", "--staged", "--worktree"],
                &restore,
            ),
        )
        .await?;
    }
    if !remove.is_empty() {
        literal(
            &top,
            &with_paths(&["rm", "--cached", "-r", "-q", "--ignore-unmatch"], &remove),
        )
        .await?;
        for file in &remove {
            let path = inside(Path::new(&top), file)?;
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("Could not delete {file}: {e}")),
            }
        }
    }
    Ok(())
}

/// Commits what is in the index. Returns the new commit as `hash subject`.
///
/// # Errors
/// An empty message, nothing staged, or git's own refusal.
pub async fn commit_staged(dir: &str, message: &str) -> Result<String, String> {
    let message = message.trim();
    if message.is_empty() {
        return Err("A commit needs a message.".to_owned());
    }
    git(dir, &["commit", "-m", message]).await?;
    git(dir, &["log", "-1", "--format=%h %s"]).await
}

/// Whether anything is staged.
#[must_use]
pub fn any_staged(files: &[WorkFile]) -> bool {
    files.iter().any(|f| f.staged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn porcelain_reads_marks_and_what_is_staged() {
        let text = "M  staged.rs\0 M edited.rs\0MM both.rs\0A  new.rs\0?? untracked.rs\0 D gone.rs\0R  new name.rs\0old name.rs\0UU clash.rs\0!! ignored.log\0";
        let seen: Vec<_> = parse_porcelain(text)
            .iter()
            .map(|f| {
                (
                    f.path.clone(),
                    f.status,
                    f.staged,
                    f.unstaged,
                    f.old_path.clone(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("staged.rs".to_owned(), 'M', true, false, None),
                ("edited.rs".to_owned(), 'M', false, true, None),
                ("both.rs".to_owned(), 'M', true, true, None),
                ("new.rs".to_owned(), 'A', true, false, None),
                ("untracked.rs".to_owned(), 'A', false, true, None),
                ("gone.rs".to_owned(), 'D', false, true, None),
                (
                    "new name.rs".to_owned(),
                    'R',
                    true,
                    false,
                    Some("old name.rs".to_owned())
                ),
                ("clash.rs".to_owned(), 'U', false, true, None),
            ]
        );
        assert!(parse_porcelain("").is_empty());
        assert!(any_staged(&parse_porcelain("M  a\0")));
        assert!(!any_staged(&parse_porcelain("?? a\0 M b\0")));
        assert!(
            !any_staged(&parse_porcelain("UU a\0AA b\0")),
            "a conflict is not staged"
        );
    }

    #[test]
    fn a_path_that_leaves_the_repository_is_refused() {
        let top = std::env::temp_dir().join(format!("viv-inside-{}", std::process::id()));
        std::fs::create_dir_all(top.join("src")).expect("made");
        assert!(inside(&top, "src/a.rs").is_ok());
        assert!(inside(&top, "./a.rs").is_ok());
        for bad in [
            "",
            "  ",
            "../outside.txt",
            "src/../../outside.txt",
            "/etc/passwd",
        ] {
            assert!(inside(&top, bad).is_err(), "{bad:?} must be refused");
        }
        #[cfg(windows)]
        for bad in ["C:\\Windows\\x.txt", "\\\\server\\share\\x"] {
            assert!(inside(&top, bad).is_err(), "{bad:?} must be refused");
        }
        let _ = std::fs::remove_dir_all(&top);
    }

    fn have_git() -> bool {
        std::process::Command::new("git")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    }

    async fn run(dir: &str, args: &[&str]) {
        let mut all = vec![
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
        ];
        all.extend_from_slice(args);
        git(dir, &all).await.expect("git runs");
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn the_working_tree_stages_unstages_discards_and_commits() {
        if !have_git() {
            return;
        }
        let base = std::env::temp_dir().join(format!("viv-git-work-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("repo");
        std::fs::create_dir_all(&dir).expect("made");
        // A file beside the repository, which no move may reach.
        std::fs::write(base.join("outside.txt"), "keep\n").expect("written");
        let d = dir.display().to_string();
        run(&d, &["init", "-q", "-b", "main"]).await;
        for (key, value) in [
            ("user.email", "t@t"),
            ("user.name", "t"),
            ("commit.gpgsign", "false"),
        ] {
            git(&d, &["config", key, value]).await.expect("configured");
        }
        assert_eq!(work_files(&d).await, Ok(Vec::new()));
        std::fs::write(dir.join("a.txt"), "one\ntwo\n").expect("written");
        std::fs::write(dir.join("b.txt"), "b\n").expect("written");
        run(&d, &["add", "."]).await;
        run(&d, &["commit", "-qm", "first"]).await;

        std::fs::write(dir.join("a.txt"), "one\nTWO\nthree\n").expect("written");
        std::fs::remove_file(dir.join("b.txt")).expect("removed");
        std::fs::write(dir.join("new.txt"), "x\ny\n").expect("written");
        let files = work_files(&d).await.expect("status");
        let seen: Vec<_> = files
            .iter()
            .map(|f| (f.path.as_str(), f.status, f.staged, f.added, f.removed))
            .collect();
        assert_eq!(
            seen,
            [
                ("a.txt", 'M', false, Some(2), Some(1)),
                ("b.txt", 'D', false, Some(0), Some(1)),
                ("new.txt", 'A', false, Some(2), Some(0)),
            ]
        );

        stage(&d, &["a.txt".to_owned(), "new.txt".to_owned()])
            .await
            .expect("staged");
        let files = work_files(&d).await.expect("status");
        assert!(files.iter().filter(|f| f.staged).count() == 2);
        unstage(&d, &["new.txt".to_owned()])
            .await
            .expect("unstaged");
        let files = work_files(&d).await.expect("status");
        assert!(
            files
                .iter()
                .find(|f| f.path == "new.txt")
                .is_some_and(|f| !f.staged)
        );

        // A path that escapes is refused whatever the move, and nothing outside changes.
        for escape in ["../outside.txt", "/etc/hostname"] {
            let named = [escape.to_owned()];
            assert!(stage(&d, &named).await.is_err());
            assert!(unstage(&d, &named).await.is_err());
            assert!(discard(&d, &named).await.is_err());
        }
        assert_eq!(
            std::fs::read_to_string(base.join("outside.txt")).expect("kept"),
            "keep\n"
        );

        // Discard: a tracked file returns to the last commit, a new one is deleted, and only the named ones.
        discard(
            &d,
            &["a.txt".to_owned(), "b.txt".to_owned(), "new.txt".to_owned()],
        )
        .await
        .expect("discarded");
        // A checkout may turn line endings into the platform's.
        let back = std::fs::read_to_string(dir.join("a.txt")).expect("back");
        assert_eq!(back.replace("\r\n", "\n"), "one\ntwo\n");
        assert!(dir.join("b.txt").exists());
        assert!(!dir.join("new.txt").exists());
        assert_eq!(work_files(&d).await, Ok(Vec::new()));

        std::fs::write(dir.join("a.txt"), "changed\n").expect("written");
        std::fs::write(dir.join("keep.txt"), "untouched\n").expect("written");
        assert!(commit_staged(&d, "nothing staged").await.is_err());
        stage(&d, &["a.txt".to_owned()]).await.expect("staged");
        assert!(commit_staged(&d, "  ").await.is_err());
        let made = commit_staged(&d, "Change a").await.expect("committed");
        assert!(made.ends_with("Change a"), "{made}");
        // The file that was not staged is still waiting.
        let left = work_files(&d).await.expect("status");
        assert_eq!(
            left.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
            ["keep.txt"]
        );
        // A path is a name, not a pattern, and a file in a folder is found in HEAD.
        std::fs::create_dir_all(dir.join("sub")).expect("made");
        std::fs::write(dir.join("sub").join("deep.txt"), "d\n").expect("written");
        std::fs::write(dir.join("a[b].txt"), "star\n").expect("written");
        std::fs::write(dir.join("ab.txt"), "plain\n").expect("written");
        let three = ["sub/deep.txt", "a[b].txt", "ab.txt"].map(str::to_owned);
        stage(&d, &three).await.expect("staged");
        commit_staged(&d, "Add more").await.expect("committed");
        std::fs::write(dir.join("sub").join("deep.txt"), "d2\n").expect("written");
        std::fs::write(dir.join("a[b].txt"), "star2\n").expect("written");
        std::fs::write(dir.join("ab.txt"), "plain2\n").expect("written");
        discard(&d, &three[..2]).await.expect("discarded");
        let read = |name: &str| {
            let text = std::fs::read_to_string(dir.join(name)).expect("read");
            text.replace("\r\n", "\n")
        };
        assert_eq!(read("sub/deep.txt"), "d\n");
        assert_eq!(read("a[b].txt"), "star\n");
        assert_eq!(
            read("ab.txt"),
            "plain2\n",
            "a file that was not named keeps its change"
        );
        discard(&d, &three[2..]).await.expect("discarded");
        // A staged rename is two names: discarding both brings the original back and removes the new one.
        std::fs::write(dir.join("keep.txt"), "x\n").expect("written");
        stage(&d, &["keep.txt".to_owned()]).await.expect("staged");
        commit_staged(&d, "Add keep").await.expect("committed");
        git(&d, &["mv", "keep.txt", "moved.txt"])
            .await
            .expect("moved");
        let files = work_files(&d).await.expect("status");
        assert_eq!(files.len(), 1);
        assert_eq!(
            (
                files[0].status,
                files[0].path.as_str(),
                files[0].old_path.as_deref()
            ),
            ('R', "moved.txt", Some("keep.txt"))
        );
        discard(&d, &["moved.txt".to_owned(), "keep.txt".to_owned()])
            .await
            .expect("discarded");
        assert!(dir.join("keep.txt").exists() && !dir.join("moved.txt").exists());
        assert_eq!(work_files(&d).await, Ok(Vec::new()));
        let _ = std::fs::remove_dir_all(&base);
    }
}
