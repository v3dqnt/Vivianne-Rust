//! Jujutsu, in a repository that has it beside Git (`jj git init --colocate`, or `jj git clone`). Reads that Git
//! answers the same keep going through Git. What Git would get wrong in such a repository goes through `jj`: where
//! it stands (Git sees a detached HEAD), committing, bookmarks, fetching and pushing, and undoing.

use std::path::Path;

use crate::proc::quiet;

/// Whether `dir` is in a Jujutsu repository: it or a folder above it has `.jj`.
#[must_use]
pub fn is_jj(dir: &str) -> bool {
    Path::new(dir).ancestors().any(|d| d.join(".jj").is_dir())
}

/// Runs `jj` in `dir`: its output, or what it said on stderr as the error.
///
/// # Errors
/// When jj cannot start or exits with a failure.
pub async fn jj(dir: &str, args: &[&str]) -> Result<String, String> {
    let out = quiet("jj")
        .args(["--no-pager", "--color", "never"])
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .await
        .map_err(|e| format!("failed to run jj: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    Err(if err.is_empty() {
        format!("jj {} failed", args.join(" "))
    } else {
        err
    })
}

/// The branch a jj working copy is on: the nearest bookmark at or below it, or its parent's short change id when
/// nothing there has one.
pub async fn branch(dir: &str) -> Option<String> {
    let names = jj(
        dir,
        &[
            "log",
            "--no-graph",
            "-r",
            "latest(::@ & bookmarks())",
            "-T",
            "local_bookmarks.map(|b| b.name()).join(\",\")",
        ],
    )
    .await
    .ok()?;
    if let Some(name) = names.split(',').map(str::trim).find(|n| !n.is_empty()) {
        return Some(name.to_owned());
    }
    jj(
        dir,
        &[
            "log",
            "--no-graph",
            "-r",
            "@-",
            "-T",
            "change_id.shortest(8)",
        ],
    )
    .await
    .ok()
    .filter(|id| !id.is_empty())
}

/// The local bookmarks on the commit the working copy sits on: the branch a commit should carry forward.
async fn bookmarks_on_parent(dir: &str) -> Vec<String> {
    jj(
        dir,
        &[
            "log",
            "--no-graph",
            "-r",
            "@-",
            "-T",
            "local_bookmarks.map(|b| b.name()).join(\"\\n\")",
        ],
    )
    .await
    .unwrap_or_default()
    .lines()
    .map(|l| l.trim().trim_end_matches('*').to_owned())
    .filter(|l| !l.is_empty())
    .collect()
}

/// Commits the named files, or everything that changed, and moves the branch's bookmarks on to it. Returns the new
/// commit as `hash subject`.
///
/// # Errors
/// An empty message, or jj's own refusal.
pub async fn commit(dir: &str, message: &str, files: Option<&[String]>) -> Result<String, String> {
    let message = message.trim();
    if message.is_empty() {
        return Err("A commit needs a message.".to_owned());
    }
    let carried = bookmarks_on_parent(dir).await;
    let mut args = vec!["commit", "-m", message];
    if let Some(files) = files.filter(|f| !f.is_empty()) {
        args.push("--");
        args.extend(files.iter().map(String::as_str));
    }
    jj(dir, &args).await?;
    for name in &carried {
        jj(dir, &["bookmark", "set", name, "-r", "@-"]).await?;
    }
    jj(
        dir,
        &[
            "log",
            "--no-graph",
            "-r",
            "@-",
            "-T",
            "commit_id.short(7) ++ \" \" ++ description.first_line()",
        ],
    )
    .await
}

/// Fetches, then pushes the branch: its bookmark, or, with none, the commit under a bookmark jj names for it.
///
/// # Errors
/// A conflicted bookmark, or jj's own refusal.
pub async fn sync(dir: &str, pull: bool, push: bool) -> Result<String, String> {
    let mut done = Vec::new();
    if pull {
        jj(dir, &["git", "fetch"]).await?;
        done.push("pulled");
    }
    if push {
        let names = bookmarks_on_parent(dir).await;
        let mut args = vec!["git", "push"];
        if names.is_empty() {
            args.extend(["--change", "@-"]);
        } else {
            for name in &names {
                args.extend(["--bookmark", name.as_str()]);
            }
        }
        jj(dir, &args).await.map_err(|e| {
            if e.contains("conflict") {
                "This branch and its upstream have both moved. Rebase them (the agent can do it), then sync.".to_owned()
            } else {
                e
            }
        })?;
        done.push("pushed");
    }
    Ok(if done.is_empty() {
        "Nothing to do.".to_owned()
    } else {
        done.join(" and ")
    })
}

/// A new bookmark on the commit the working copy sits on, so the next commit carries it forward.
///
/// # Errors
/// An invalid or taken name.
pub async fn create_branch(dir: &str, name: &str) -> Result<(), String> {
    jj(dir, &["bookmark", "create", name.trim(), "-r", "@-"])
        .await
        .map(|_| ())
}

/// Starts a new change on top of a branch, or a pull request's head (`pr`), fetching it first when it is only on
/// `origin`.
///
/// # Errors
/// An unknown branch.
pub async fn checkout(dir: &str, branch: &str, pr: Option<u64>) -> Result<String, String> {
    let branch = branch.trim();
    if branch.is_empty() || branch.starts_with('-') {
        return Err("No branch to check out.".to_owned());
    }
    if let Some(n) = pr {
        super::git(
            dir,
            &[
                "fetch",
                "origin",
                &format!("+pull/{n}/head:refs/heads/{branch}"),
            ],
        )
        .await?;
        jj(dir, &["git", "import"]).await?;
    } else if jj(dir, &["log", "--no-graph", "-r", branch, "-T", "\"\""])
        .await
        .is_err()
    {
        jj(dir, &["git", "fetch", "--branch", branch]).await?;
        jj(dir, &["bookmark", "track", &format!("{branch}@origin")])
            .await
            .map_err(|_| format!("There's no branch '{branch}' here or on origin."))?;
    }
    jj(dir, &["new", branch]).await?;
    Ok(dir.to_owned())
}

#[cfg(test)]
mod tests {
    use super::super::{Direction, checkout, commit, create_branch, summary, sync};
    use super::{Path, is_jj};

    /// A colocated repository in a fresh folder, with jj's user set so it asks nothing; `None` without jj.
    fn repo(name: &str) -> Option<String> {
        if which::which("jj").is_err() {
            eprintln!("jj is not installed: skipped");
            return None;
        }
        let dir = std::env::temp_dir().join(format!("viv-jj-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let dir = dir.to_string_lossy().into_owned();
        run(&dir, &["git", "init", "--colocate"]);
        run(&dir, &["config", "set", "--repo", "user.name", "Test"]);
        run(
            &dir,
            &["config", "set", "--repo", "user.email", "test@example.com"],
        );
        Some(dir)
    }

    fn run(dir: &str, args: &[&str]) -> String {
        let out = crate::proc::quiet_std("jj")
            .args(["--no-pager", "--color", "never"])
            .args(args)
            .current_dir(dir)
            .output()
            .expect("jj runs");
        assert!(
            out.status.success(),
            "jj {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim_end().to_owned()
    }

    #[tokio::test]
    async fn where_a_jj_repository_stands_is_its_bookmark_not_a_detached_head() {
        let Some(dir) = repo("summary") else { return };
        std::fs::write(Path::new(&dir).join("a.txt"), "one\n").expect("a file");
        run(&dir, &["commit", "-m", "first"]);
        run(&dir, &["bookmark", "create", "feature", "-r", "@-"]);
        std::fs::write(Path::new(&dir).join("b.txt"), "two\n").expect("a file");
        let s = summary(&dir).await.expect("a repository");
        assert!(is_jj(&dir));
        assert_eq!(s.branch, "feature");
        assert_eq!(s.untracked + s.unstaged + s.staged, 1);
        assert_eq!(
            s.last_commit.as_deref().map(|l| l.contains("first")),
            Some(true)
        );
    }

    #[tokio::test]
    async fn committing_moves_the_branch_on_and_leaves_an_empty_change_to_work_in() {
        let Some(dir) = repo("commit") else { return };
        create_branch(&dir, "feature").await.expect("a branch");
        std::fs::write(Path::new(&dir).join("a.txt"), "one\n").expect("a file");
        commit(&dir, "one", None).await.expect("committed");
        std::fs::write(Path::new(&dir).join("b.txt"), "two\n").expect("a file");
        std::fs::write(Path::new(&dir).join("c.txt"), "kept\n").expect("a file");
        let said = commit(&dir, "two", Some(&["b.txt".to_owned()]))
            .await
            .expect("committed");
        assert!(said.ends_with(" two"), "{said}");
        assert_eq!(
            run(
                &dir,
                &[
                    "log",
                    "--no-graph",
                    "-r",
                    "feature",
                    "-T",
                    "description.first_line()"
                ]
            ),
            "two"
        );
        assert_eq!(
            run(
                &dir,
                &[
                    "log",
                    "--no-graph",
                    "-r",
                    "feature-",
                    "-T",
                    "description.first_line()"
                ]
            ),
            "one"
        );
        // What was not named stays in the change being worked on.
        assert_eq!(run(&dir, &["diff", "--name-only", "-r", "@"]), "c.txt");
        assert!(commit(&dir, "  ", None).await.is_err());
    }

    /// A bare Git repository beside it, added as `origin`.
    fn origin(dir: &str) -> String {
        let bare = format!("{dir}-origin.git");
        let _ = std::fs::remove_dir_all(&bare);
        let made = crate::proc::git_std(false)
            .args(["init", "--bare", "-q", &bare])
            .output()
            .expect("git runs");
        assert!(made.status.success());
        run(dir, &["git", "remote", "add", "origin", &bare]);
        bare
    }

    fn remote_subject(bare: &str, branch: &str) -> String {
        let out = crate::proc::git_std(false)
            .args(["--git-dir", bare, "log", "-1", "--format=%s", branch])
            .output()
            .expect("git runs");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    #[tokio::test]
    async fn pushing_sends_the_branch_even_though_git_sees_a_detached_head() {
        let Some(dir) = repo("push") else { return };
        let bare = origin(&dir);
        create_branch(&dir, "feature").await.expect("a branch");
        std::fs::write(Path::new(&dir).join("a.txt"), "one\n").expect("a file");
        commit(&dir, "one", None).await.expect("committed");
        run(&dir, &["status"]);
        sync(&dir, Direction::Push).await.expect("pushed");
        assert_eq!(remote_subject(&bare, "feature"), "one");
        std::fs::write(Path::new(&dir).join("b.txt"), "two\n").expect("a file");
        commit(&dir, "two", None).await.expect("committed");
        run(&dir, &["status"]);
        sync(&dir, Direction::Both).await.expect("synced");
        assert_eq!(remote_subject(&bare, "feature"), "two");
    }

    #[tokio::test]
    async fn work_done_in_jj_is_committed_and_pushed_on_its_bookmark() {
        let Some(dir) = repo("native") else { return };
        let bare = origin(&dir);
        std::fs::write(Path::new(&dir).join("a.txt"), "one\n").expect("a file");
        run(&dir, &["commit", "-m", "one"]);
        run(&dir, &["bookmark", "create", "topic", "-r", "@-"]);
        sync(&dir, Direction::Push).await.expect("pushed");
        assert_eq!(remote_subject(&bare, "topic"), "one");
        std::fs::write(Path::new(&dir).join("b.txt"), "two\n").expect("a file");
        commit(&dir, "two", None).await.expect("committed");
        assert_eq!(
            run(
                &dir,
                &[
                    "log",
                    "--no-graph",
                    "-r",
                    "topic",
                    "-T",
                    "description.first_line()"
                ]
            ),
            "two"
        );
        sync(&dir, Direction::Push).await.expect("pushed");
        assert_eq!(remote_subject(&bare, "topic"), "two");
    }

    #[tokio::test]
    async fn checking_out_a_branch_only_on_origin_starts_work_on_top_of_it() {
        let Some(dir) = repo("checkout") else { return };
        let bare = origin(&dir);
        std::fs::write(Path::new(&dir).join("a.txt"), "one\n").expect("a file");
        run(&dir, &["commit", "-m", "theirs"]);
        run(&dir, &["bookmark", "create", "theirs", "-r", "@-"]);
        run(&dir, &["git", "push", "--bookmark", "theirs"]);
        run(&dir, &["bookmark", "delete", "theirs"]);
        run(&dir, &["new", "root()"]);
        let Some(other) = repo("checkout-clone") else {
            return;
        };
        run(&other, &["git", "remote", "add", "origin", &bare]);
        assert_eq!(
            checkout(&other, "theirs", None).await.as_deref(),
            Ok(other.as_str())
        );
        assert_eq!(
            run(
                &other,
                &[
                    "log",
                    "--no-graph",
                    "-r",
                    "@-",
                    "-T",
                    "description.first_line()"
                ]
            ),
            "theirs"
        );
        assert_eq!(
            summary(&other).await.map(|s| s.branch).as_deref(),
            Some("theirs")
        );
        assert!(checkout(&other, "nowhere", None).await.is_err());
    }
}
