//! Tests for `mod.rs`.

use super::*;

#[test]
fn porcelain_v2_is_counted() {
    let text = "# branch.oid abc\n# branch.head feature/x\n# branch.upstream origin/feature/x\n# branch.ab +2 -1\n1 M. N... 100644 100644 100644 a b src/a.rs\n1 .M N... 100644 100644 100644 a b src/b.rs\n1 MM N... 100644 100644 100644 a b src/c.rs\nu UU N... 100644 100644 100644 100644 a b c src/d.rs\n? new.txt\n? other.txt";
    let s = parse_status(text);
    assert_eq!(s.branch, "feature/x");
    assert_eq!(s.upstream.as_deref(), Some("origin/feature/x"));
    assert_eq!((s.ahead, s.behind), (2, 1));
    assert_eq!(
        (s.staged, s.unstaged, s.untracked, s.conflicted),
        (2, 2, 2, 1)
    );
    assert_eq!(s.changed(), 7);
    assert_eq!(s.attention(false), Some(Attention::Red));
}

#[test]
fn attention_follows_the_work_left() {
    let clean = Summary::default();
    assert_eq!(clean.attention(false), None);
    assert_eq!(clean.attention(true), Some(Attention::Red));
    assert_eq!(
        Summary {
            ahead: 1,
            ..Summary::default()
        }
        .attention(false),
        Some(Attention::Amber)
    );
}

#[test]
fn a_pull_request_reply_is_read_from_its_json() {
    let (title, body) = parse_suggestion(
        "Here:\n{\"title\": \"Add x\", \"body\": \"## What\\n- x\"}",
        true,
        "branch",
    );
    assert_eq!((title.as_str(), body.as_str()), ("Add x", "## What\n- x"));
    let (title, _) = parse_suggestion("not json", true, "branch");
    assert_eq!(title, "branch");
}

#[test]
fn a_commit_reply_splits_into_a_summary_and_details() {
    let (title, body) = parse_suggestion(
        "`Fix the login timeout\n\nThe cookie expired early.`",
        false,
        "",
    );
    assert_eq!(
        (title.as_str(), body.as_str()),
        ("Fix the login timeout", "The cookie expired early.")
    );
}

#[tokio::test]
async fn a_repository_commits_diffs_and_syncs_nothing_without_a_remote() {
    let dir = std::env::temp_dir().join(format!("viv-git-tab-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_default();
    let d = dir.to_string_lossy().into_owned();
    let _ = git(&d, &["init", "-q", "-b", "main"]).await;
    let _ = git(&d, &["config", "user.email", "t@t"]).await;
    let _ = git(&d, &["config", "user.name", "t"]).await;
    std::fs::write(dir.join("a.txt"), "one\n").unwrap_or_default();
    assert_eq!(
        summary(&d).await.map(|s| (s.branch, s.untracked)),
        Some(("main".to_owned(), 1))
    );
    let stat = diff_stat(&d, false).await;
    assert_eq!(
        stat,
        [FileChange {
            path: "a.txt".into(),
            added: 1,
            removed: 0,
            status: "??".into()
        }]
    );
    assert!(
        diff_file(&d, "a.txt", false, None, false)
            .await
            .contains("+one"),
        "a new file reads as additions"
    );
    let made = commit(&d, "Add a", None).await;
    assert!(
        made.as_deref().is_ok_and(|m| m.ends_with("Add a")),
        "{made:?}"
    );
    assert_eq!(summary(&d).await.map(|s| s.changed()), Some(0));
    assert!(
        commit(&d, "  ", None).await.is_err(),
        "a message is required"
    );
    std::fs::write(dir.join("a.txt"), "two\n").unwrap_or_default();
    let diff = diff_file(&d, "a.txt", false, Some(3), false).await;
    assert!(diff.contains("-one") && diff.contains("+two"), "{diff}");
    assert_eq!(log(&d, 5).await.len(), 1);
    // A renamed file is listed under its new name, which `diff_file` can then find.
    let _ = git(&d, &["mv", "a.txt", "b.txt"]).await;
    let renamed = diff_stat(&d, true).await;
    assert!(
        renamed.iter().all(|c| !c.path.contains("=>")),
        "{renamed:?}"
    );
    assert_eq!(
        branches(&d).await.iter().filter(|b| b.is_current).count(),
        1
    );
    assert!(
        sync(&d, Direction::Pull)
            .await
            .is_ok_and(|r| r == "Nothing to do.")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
