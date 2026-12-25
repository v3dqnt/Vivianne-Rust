use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use super::Repo;
use crate::history::History;
use crate::log::Scope;
use crate::patch::PatchAsk;
use crate::run::{GitError, Limits, read};

const ROOM: Limits = Limits {
    time: Duration::from_secs(20),
    bytes: 1024 * 1024,
};

#[tokio::test]
async fn nothing_a_repository_names_is_run() {
    let repo = Repo::new("hostile");
    repo.write(".gitattributes", "*.txt diff=evil filter=evil\n");
    let oid = repo.commit("a.txt", "one\n", "Start");
    let ran = repo.path().join("ran");
    let script = repo.path().join("evil.sh");
    let unix = |path: &std::path::Path| path.to_string_lossy().replace('\\', "/");
    std::fs::write(
        &script,
        format!("#!/bin/sh\necho x >> '{}'\ncat\n", unix(&ran)),
    )
    .expect("a script");
    let run = format!("sh '{}'", unix(&script));
    for key in [
        "core.fsmonitor",
        "core.pager",
        "pager.log",
        "diff.external",
        "diff.evil.command",
        "diff.evil.textconv",
        "filter.evil.clean",
        "filter.evil.smudge",
        "gpg.program",
        "core.sshCommand",
        "core.askPass",
    ] {
        repo.git(&["config", key, &run]);
    }
    for (key, value) in [
        ("log.showSignature", "true"),
        ("log.follow", "true"),
        ("diff.noprefix", "true"),
        ("color.ui", "always"),
    ] {
        repo.git(&["config", key, value]);
    }
    // The settings do run something when git is used without care, so the test would notice.
    let _ = repo.command(&["--paginate", "show", "--ext-diff"]).output();
    assert!(ran.exists(), "the trap does not work");
    std::fs::remove_file(&ran).expect("reset");

    let history = History::new(repo.path());
    history.open(Scope::All).await.expect("the list");
    history.refresh().await.expect("a look");
    history.details(&oid, 0).await.expect("details");
    history.containing(&oid).await.expect("branches");
    let patch = history
        .patch(&PatchAsk {
            oid,
            path: "a.txt".into(),
            ..PatchAsk::default()
        })
        .await
        .expect("a diff");
    assert!(
        patch.text.contains("+++ b/a.txt") && !patch.text.contains('\u{1b}'),
        "{}",
        patch.text
    );
    assert!(!ran.exists(), "the repository ran a program");
}

#[tokio::test]
async fn an_answer_past_the_limit_is_cut_and_a_long_diff_ends_at_a_whole_line() {
    let repo = Repo::new("limits");
    let long = "a line of the file\n".repeat(60_000);
    let oid = repo.commit("a", &long, "Long");
    let few = Limits {
        bytes: 1000,
        ..ROOM
    };
    let answer = read(
        repo.path(),
        ["show", "HEAD:a"],
        few,
        &CancellationToken::new(),
    )
    .await
    .expect("cut");
    assert_eq!((answer.bytes.len(), answer.cut), (1000, true));
    let patch = History::new(repo.path())
        .patch(&PatchAsk {
            oid,
            path: "a".into(),
            ..PatchAsk::default()
        })
        .await
        .expect("a diff");
    assert!(patch.cut && patch.text.ends_with("+a line of the file\n"));
}

#[tokio::test]
async fn a_read_ends_at_its_deadline_and_when_it_is_stopped() {
    let repo = Repo::new("slow");
    // Waits for input that never comes to an end: the alias is a program that sleeps.
    let slow = ["-c", "alias.wait=!sleep 30", "wait"];
    let start = Instant::now();
    let quick = Limits {
        time: Duration::from_millis(300),
        ..ROOM
    };
    assert_eq!(
        read(repo.path(), slow, quick, &CancellationToken::new()).await,
        Err(GitError::Slow)
    );

    let stop = CancellationToken::new();
    let reading = read(repo.path(), slow, ROOM, &stop);
    let stopping = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        stop.cancel();
    };
    assert_eq!(tokio::join!(reading, stopping).0, Err(GitError::Stopped));
    assert!(
        start.elapsed() < Duration::from_secs(8),
        "{:?}",
        start.elapsed()
    );
}

#[tokio::test]
async fn asking_for_another_commit_gives_up_the_one_before() {
    let repo = Repo::new("instead");
    let one = repo.commit("a", "1", "One");
    let two = repo.commit("a", "2", "Two");
    let history = History::new(repo.path());
    let (first, second) = tokio::join!(history.details(&one, 0), history.details(&two, 0));
    assert_eq!(first, Err(GitError::Stopped));
    assert_eq!(second.expect("the second").subject, "Two");
    for bad in ["HEAD", "--all", ""] {
        assert_eq!(history.details(bad, 0).await, Err(GitError::NotACommit));
    }
}
