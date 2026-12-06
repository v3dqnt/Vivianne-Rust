//! What one commit changed: its files with their marks and counts, and one file's patch. A merge commit is read
//! against its first parent, so the list says what the merge brought in. Pure parsers, then the git calls.

use super::{Commit, git, git_with};

/// One file of a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFile {
    pub path: String,
    /// The name before, for a rename.
    pub old_path: Option<String>,
    /// `A` added, `D` deleted, `M` modified, `R` renamed.
    pub status: char,
    /// `None` for a binary file.
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

/// Reads the lines of [`log`]: `hash, author, date, parents, subject`, apart by `\u{1f}`.
#[must_use]
pub fn parse_log(text: &str) -> Vec<Commit> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(5, '\u{1f}');
            Some(Commit {
                hash: parts.next()?.to_owned(),
                author: parts.next()?.to_owned(),
                date: parts.next()?.to_owned(),
                merge: parts.next()?.split(' ').count() > 1,
                message: parts.next().unwrap_or("").to_owned(),
            })
        })
        .collect()
}

/// A status letter reduced to the four that are shown: a copy reads as added, a type change as modified.
fn mark(code: &str) -> char {
    match code.chars().next() {
        Some('A' | 'C') => 'A',
        Some('D') => 'D',
        Some('R') => 'R',
        _ => 'M',
    }
}

/// Reads `git show --name-status -z`: `M\0path\0`, and `R100\0old\0new\0` for a rename.
#[must_use]
pub fn parse_name_status(text: &str) -> Vec<CommitFile> {
    let mut tokens = text.split('\0').filter(|t| !t.trim().is_empty());
    let mut files = Vec::new();
    while let Some(code) = tokens.next() {
        let code = code.trim();
        let renamed = code.starts_with('R') || code.starts_with('C');
        let Some(first) = tokens.next() else { break };
        let (old_path, path) = if renamed {
            let Some(second) = tokens.next() else { break };
            (Some(first.to_owned()), second.to_owned())
        } else {
            (None, first.to_owned())
        };
        files.push(CommitFile {
            path,
            old_path,
            status: mark(code),
            added: None,
            removed: None,
        });
    }
    files
}

/// Reads `git show --numstat -z`: `1\t2\tpath\0`, `-\t-\tpath\0` for a binary file, and `1\t2\t\0old\0new\0` for a
/// rename. Gives `(path, added, removed)`, the path being the new name.
#[must_use]
pub fn parse_numstat(text: &str) -> Vec<(String, Option<u32>, Option<u32>)> {
    let mut tokens = text.split('\0').filter(|t| !t.is_empty());
    let mut counts = Vec::new();
    while let Some(token) = tokens.next() {
        let mut parts = token.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let path = if path.is_empty() {
            // A rename: the old name, then the new one, as their own entries.
            let _old = tokens.next();
            let Some(new) = tokens.next() else { break };
            new.to_owned()
        } else {
            path.to_owned()
        };
        counts.push((path, added.parse().ok(), removed.parse().ok()));
    }
    counts
}

/// The two readings joined by path.
#[must_use]
pub fn merge(
    mut files: Vec<CommitFile>,
    counts: &[(String, Option<u32>, Option<u32>)],
) -> Vec<CommitFile> {
    for file in &mut files {
        if let Some((_, added, removed)) = counts.iter().find(|(path, _, _)| *path == file.path) {
            (file.added, file.removed) = (*added, *removed);
        }
    }
    files
}

/// What a commit changed, in total: the numbers on its row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CommitStat {
    pub files: u32,
    pub added: u32,
    pub removed: u32,
}

impl CommitStat {
    /// The totals of a commit's files (a binary file counts as a file and adds no lines).
    #[must_use]
    pub fn of(files: &[CommitFile]) -> Self {
        Self {
            files: u32::try_from(files.len()).unwrap_or(u32::MAX),
            added: files.iter().filter_map(|f| f.added).sum(),
            removed: files.iter().filter_map(|f| f.removed).sum(),
        }
    }
}

/// Reads `git log --numstat --format=%x01%H`: each commit's hash after a `\x01`, then its `added\tremoved\tpath`
/// lines.
#[must_use]
pub fn parse_log_numstat(text: &str) -> Vec<(String, CommitStat)> {
    let mut stats: Vec<(String, CommitStat)> = Vec::new();
    for line in text.lines() {
        if let Some(hash) = line.strip_prefix('\u{1}') {
            stats.push((hash.trim().to_owned(), CommitStat::default()));
        } else if let Some((_, stat)) = stats.last_mut() {
            let mut parts = line.splitn(3, '\t');
            if let (Some(added), Some(removed), Some(_path)) =
                (parts.next(), parts.next(), parts.next())
            {
                stat.files += 1;
                stat.added += added.parse().unwrap_or(0);
                stat.removed += removed.parse().unwrap_or(0);
            }
        }
    }
    stats
}

/// The totals of the newest `limit` commits, one git call.
pub async fn log_stats(dir: &str, limit: u32) -> Vec<(String, CommitStat)> {
    let n = format!("-n{}", limit.clamp(1, 500));
    let base = ["log", &n, "--numstat", "-M", "--format=%x01%H"];
    // A merge is read against its first parent (git 2.31 or later); an older git leaves it with no files.
    let mut with_merges = base.to_vec();
    with_merges.push("--diff-merges=first-parent");
    let text = match git(dir, &with_merges).await {
        Ok(text) => text,
        Err(_) => git(dir, &base).await.unwrap_or_default(),
    };
    parse_log_numstat(&text)
}

/// The digits of a pull request number, or nothing.
fn pr_digits(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|n| *n > 0)
}

/// The pull request a commit subject names, with no network: GitHub's merge commit ("Merge pull request #123 from
/// owner/branch") or the squash and rebase suffix ("Fix thing (#123)"). A "#123" anywhere else ("fixes #123") is no
/// pull request of this commit.
#[must_use]
pub fn pr_number(subject: &str) -> Option<u64> {
    let subject = subject.trim();
    if let Some(rest) = subject.strip_prefix("Merge pull request #") {
        let (digits, after) = rest.split_once(' ')?;
        return after
            .starts_with("from ")
            .then(|| pr_digits(digits))
            .flatten();
    }
    let (_, tail) = subject.strip_suffix(')')?.rsplit_once(" (#")?;
    pr_digits(tail)
}

/// Reads `git rev-list`: one full hash a line; anything else (an error's words) is left out.
#[must_use]
pub fn parse_rev_list(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| l.len() >= 7 && l.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_owned)
        .collect()
}

/// The most commits of one pull request that are looked for.
const BRANCH_LIMIT: &str = "--max-count=500";

/// The commits a merge brought in: those reachable from its second parent and not from its first, newest first.
/// Empty for a commit that is not a merge, or when git cannot say.
pub async fn merge_branch_commits(dir: &str, hash: &str) -> Vec<String> {
    let Ok(hash) = plain(hash) else {
        return Vec::new();
    };
    let range = format!("{hash}^1..{hash}^2");
    git(dir, &["rev-list", BRANCH_LIMIT, &range])
        .await
        .map(|text| parse_rev_list(&text))
        .unwrap_or_default()
}

/// Runs git with every path after `--` taken as it is written: `a[b].txt` names that file, not a pattern.
pub(super) async fn literal(dir: &str, args: &[&str]) -> Result<String, String> {
    git_with(
        std::path::Path::new(dir),
        &[("GIT_LITERAL_PATHSPECS", std::path::Path::new("1"))],
        args,
    )
    .await
}

/// A hash that cannot be taken for an option.
fn plain(hash: &str) -> Result<&str, String> {
    let hash = hash.trim();
    if hash.is_empty() || hash.starts_with('-') {
        return Err("Not a commit.".to_owned());
    }
    Ok(hash)
}

/// The files of a commit with their marks and counts (a merge: against its first parent).
///
/// # Errors
/// An unknown commit, or git's own refusal.
pub async fn commit_files(dir: &str, hash: &str) -> Result<Vec<CommitFile>, String> {
    let hash = plain(hash)?;
    let status = git(
        dir,
        &[
            "show",
            "--first-parent",
            "--format=",
            "-M",
            "-z",
            "--name-status",
            hash,
        ],
    )
    .await?;
    let counts = git(
        dir,
        &[
            "show",
            "--first-parent",
            "--format=",
            "-M",
            "-z",
            "--numstat",
            hash,
        ],
    )
    .await?;
    Ok(merge(parse_name_status(&status), &parse_numstat(&counts)))
}

/// One file's patch in a commit (a merge: against its first parent); empty when git has none to give.
pub async fn commit_patch(dir: &str, hash: &str, path: &str) -> String {
    let Ok(hash) = plain(hash) else {
        return String::new();
    };
    literal(
        dir,
        &[
            "show",
            "--first-parent",
            "--format=",
            "-M",
            hash,
            "--",
            path,
        ],
    )
    .await
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_line_says_whether_the_commit_is_a_merge() {
        let text = "aaa\u{1f}Ann\u{1f}2026-01-02T03:04:05+00:00\u{1f}bbb\u{1f}Fix it\nccc\u{1f}Bo\u{1f}2026-01-01T00:00:00+00:00\u{1f}ddd eee\u{1f}Merge x\nfff\u{1f}Cy\u{1f}2025-12-31T00:00:00+00:00\u{1f}\u{1f}First: a\u{1f}b";
        let commits = parse_log(text);
        assert_eq!(
            commits.iter().map(|c| c.merge).collect::<Vec<_>>(),
            [false, true, false]
        );
        assert_eq!(commits[0].message, "Fix it");
        // A root commit has no parents, and a subject may hold the separator.
        assert_eq!(commits[2].message, "First: a\u{1f}b");
        assert!(parse_log("").is_empty());
    }

    #[test]
    fn name_status_reads_each_kind_of_change() {
        let text = "A\0new.rs\0M\0src/a.rs\0D\0gone.rs\0R100\0old name.rs\0new name.rs\0T\0link\0";
        let files = parse_name_status(text);
        let seen: Vec<_> = files
            .iter()
            .map(|f| (f.status, f.path.as_str(), f.old_path.as_deref()))
            .collect();
        assert_eq!(
            seen,
            [
                ('A', "new.rs", None),
                ('M', "src/a.rs", None),
                ('D', "gone.rs", None),
                ('R', "new name.rs", Some("old name.rs")),
                ('M', "link", None),
            ]
        );
    }

    #[test]
    fn name_status_ignores_a_leading_separator_and_an_empty_text() {
        assert!(parse_name_status("").is_empty());
        assert!(parse_name_status("\0\n").is_empty());
        assert_eq!(parse_name_status("\0M\0a\0").len(), 1);
        // A cut-off entry is dropped, not guessed at.
        assert!(parse_name_status("R90\0only-old\0").is_empty());
    }

    #[test]
    fn numstat_reads_counts_binary_files_and_renames() {
        let text = "3\t1\tsrc/a.rs\0-\t-\timg.png\x000\t0\t\0old.rs\0new.rs\0";
        assert_eq!(
            parse_numstat(text),
            [
                ("src/a.rs".to_owned(), Some(3), Some(1)),
                ("img.png".to_owned(), None, None),
                ("new.rs".to_owned(), Some(0), Some(0)),
            ]
        );
        assert!(parse_numstat("").is_empty());
    }

    #[test]
    fn the_two_readings_are_joined_by_path() {
        let files = merge(
            parse_name_status("M\0a.rs\0R90\0old.rs\0new.rs\0D\0c.rs\0"),
            &parse_numstat("2\t1\ta.rs\x004\t0\t\0old.rs\0new.rs\0"),
        );
        assert_eq!((files[0].added, files[0].removed), (Some(2), Some(1)));
        assert_eq!(files[1].path, "new.rs");
        assert_eq!((files[1].added, files[1].removed), (Some(4), Some(0)));
        assert_eq!((files[2].added, files[2].removed), (None, None));
    }

    #[test]
    fn a_log_with_numstat_gives_each_commits_totals() {
        let text =
            "\u{1}aaa\n3\t1\tsrc/a.rs\n-\t-\timg.png\n\n\u{1}bbb\n\n\u{1}ccc\n2\t0\told => new\n";
        let stat = |files, added, removed| CommitStat {
            files,
            added,
            removed,
        };
        assert_eq!(
            parse_log_numstat(text),
            [
                ("aaa".to_owned(), stat(2, 3, 1)),
                ("bbb".to_owned(), CommitStat::default()),
                ("ccc".to_owned(), stat(1, 2, 0)),
            ]
        );
        let files = merge(
            parse_name_status("A\0a\0A\0b\0"),
            &parse_numstat("5\t0\ta\0-\t-\tb\0"),
        );
        assert_eq!(CommitStat::of(&files), stat(2, 5, 0));
    }

    #[test]
    fn a_hash_that_looks_like_an_option_is_refused() {
        assert!(plain("--output=x").is_err());
        assert!(plain("  ").is_err());
        assert_eq!(plain(" abc123 "), Ok("abc123"));
    }

    #[test]
    fn a_pull_request_is_named_by_a_merge_subject_or_a_squash_suffix() {
        assert_eq!(
            pr_number("Merge pull request #123 from owner/branch"),
            Some(123)
        );
        assert_eq!(pr_number("Fix thing (#45)"), Some(45));
        assert_eq!(pr_number("  Fix thing (#45)  "), Some(45));
        assert_eq!(pr_number("Add (a) thing (#7)"), Some(7));
        // Nothing else is a pull request of the commit.
        assert_eq!(pr_number("Fix #123 in the parser"), None);
        assert_eq!(pr_number("fixes #123"), None);
        assert_eq!(pr_number("Fix thing (#12) again"), None);
        assert_eq!(pr_number("Fix thing (#)"), None);
        assert_eq!(pr_number("Fix thing (#1a)"), None);
        assert_eq!(pr_number("Fix thing (#0)"), None);
        assert_eq!(pr_number("Fix thing (#99999999999999999999999)"), None);
        assert_eq!(pr_number("Fix thing(#4)"), None);
        assert_eq!(pr_number("Merge pull request #12"), None);
        assert_eq!(pr_number("Merge pull request #x from a/b"), None);
        assert_eq!(pr_number("Merge pull request #12 into main"), None);
        assert_eq!(pr_number("Merge branch 'main' (#3 )"), None);
        assert_eq!(pr_number(""), None);
    }

    #[test]
    fn a_rev_list_is_its_hashes() {
        let a = "a".repeat(40);
        let b = "0123456789abcdef".repeat(2) + "01234567";
        assert_eq!(
            parse_rev_list(&format!("{a}\n{b}\r\n\nfatal: bad revision 'x^2'\n")),
            [a, b]
        );
        assert!(parse_rev_list("").is_empty());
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
    async fn a_commit_lists_its_files_and_a_merge_reads_against_its_first_parent() {
        if !have_git() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("viv-git-commits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("made");
        let d = dir.display().to_string();
        run(&d, &["init", "-q", "-b", "main"]).await;
        std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").expect("written");
        std::fs::write(dir.join("gone.txt"), "x\n").expect("written");
        run(&d, &["add", "."]).await;
        run(&d, &["commit", "-qm", "first"]).await;
        let first = git(&d, &["rev-parse", "HEAD"]).await.expect("hash");
        // The first commit has no parent: its files are all additions.
        let root = commit_files(&d, &first).await.expect("files");
        assert_eq!(root.len(), 2);
        assert!(root.iter().all(|f| f.status == 'A'));

        run(&d, &["switch", "-qc", "side"]).await;
        std::fs::write(dir.join("side.txt"), "s\n").expect("written");
        run(&d, &["add", "."]).await;
        run(&d, &["commit", "-qm", "side"]).await;
        run(&d, &["switch", "-q", "main"]).await;
        std::fs::write(dir.join("a.txt"), "one\n2\nthree\nfour\n").expect("written");
        std::fs::remove_file(dir.join("gone.txt")).expect("removed");
        std::fs::rename(dir.join("a.txt"), dir.join("b.txt")).expect("renamed");
        run(&d, &["add", "-A"]).await;
        run(&d, &["commit", "-qm", "main work"]).await;
        let work = git(&d, &["rev-parse", "HEAD"]).await.expect("hash");
        let files = commit_files(&d, &work).await.expect("files");
        let renamed = files.iter().find(|f| f.status == 'R').expect("a rename");
        assert_eq!(
            (renamed.path.as_str(), renamed.old_path.as_deref()),
            ("b.txt", Some("a.txt"))
        );
        assert_eq!((renamed.added, renamed.removed), (Some(2), Some(1)));
        assert!(
            files
                .iter()
                .any(|f| f.status == 'D' && f.path == "gone.txt")
        );
        assert!(commit_patch(&d, &work, "gone.txt").await.contains("-x"));

        run(&d, &["merge", "-q", "--no-ff", "-m", "merge side", "side"]).await;
        let merge_hash = git(&d, &["rev-parse", "HEAD"]).await.expect("hash");
        let merged = commit_files(&d, &merge_hash).await.expect("files");
        // Against the first parent (main), the merge brought in only the side branch's file.
        assert_eq!(
            merged
                .iter()
                .map(|f| (f.status, f.path.as_str()))
                .collect::<Vec<_>>(),
            [('A', "side.txt")]
        );
        assert!(
            commit_patch(&d, &merge_hash, "side.txt")
                .await
                .contains("+s")
        );
        // The log's totals read a merge against its first parent too.
        let stats = log_stats(&d, 10).await;
        let merged_stat = stats.iter().find(|(hash, _)| *hash == merge_hash);
        assert_eq!(
            merged_stat.map(|(_, stat)| (stat.files, stat.added)),
            Some((1, 1))
        );
        assert!(commit_files(&d, "--version").await.is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_merge_knows_the_commits_of_its_branch() {
        if !have_git() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("viv-git-branch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("made");
        let d = dir.display().to_string();
        run(&d, &["init", "-q", "-b", "main"]).await;
        std::fs::write(
            dir.join("a.txt"),
            "a
",
        )
        .expect("written");
        run(&d, &["add", "."]).await;
        run(&d, &["commit", "-qm", "first"]).await;
        run(&d, &["switch", "-qc", "side"]).await;
        let mut side = Vec::new();
        for name in ["one", "two"] {
            std::fs::write(
                dir.join(format!("{name}.txt")),
                "s
",
            )
            .expect("written");
            run(&d, &["add", "."]).await;
            run(&d, &["commit", "-qm", name]).await;
            side.insert(
                0,
                git(&d, &["rev-parse", "HEAD"])
                    .await
                    .expect("hash")
                    .trim()
                    .to_owned(),
            );
        }
        run(&d, &["switch", "-q", "main"]).await;
        std::fs::write(
            dir.join("m.txt"),
            "m
",
        )
        .expect("written");
        run(&d, &["add", "."]).await;
        run(&d, &["commit", "-qm", "main work"]).await;
        let message = "Merge pull request #7 from owner/side";
        run(&d, &["merge", "-q", "--no-ff", "-m", message, "side"]).await;
        let merged = git(&d, &["rev-parse", "HEAD"]).await.expect("hash");
        let merged = merged.trim();
        // Only the side branch's commits, newest first: not main's own, not the merge.
        assert_eq!(merge_branch_commits(&d, merged).await, side);
        // A commit that is not a merge has no branch; nor does a name that is an option.
        assert!(merge_branch_commits(&d, "HEAD~1").await.is_empty());
        assert!(merge_branch_commits(&d, "--all").await.is_empty());
        let subject = git(&d, &["log", "-n1", "--format=%s", merged])
            .await
            .expect("subject");
        assert_eq!(pr_number(&subject), Some(7));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
