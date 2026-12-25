use std::sync::Arc;

use super::Repo;
use crate::history::{FIRST, History, MORE, Row};
use crate::log::{RefKind, Scope};
use crate::run::GitError;

/// Every row shown.
fn all(history: &History) -> Vec<Arc<Row>> {
    history.rows(0, usize::MAX)
}

fn subjects(history: &History) -> Vec<String> {
    all(history)
        .iter()
        .map(|row| row.commit.subject.clone())
        .collect()
}

#[tokio::test]
async fn a_merge_of_three_is_listed_with_its_branches_and_lanes() {
    let repo = Repo::new("octopus");
    repo.commit("a", "1", "Start");
    for side in ["one", "two"] {
        repo.git(&["checkout", "-q", "-b", side, "main"]);
        repo.commit(side, side, side);
    }
    repo.git(&["checkout", "-q", "main"]);
    repo.commit("a", "2", "Main moves");
    repo.git(&["merge", "-q", "-m", "All three", "one", "two"]);
    repo.git(&["tag", "-a", "v1", "-m", "Version 1"]);

    let history = History::new(repo.path());
    let extent = history.open(Scope::All).await.expect("read");
    assert_eq!((extent.shown, extent.ended), (5, true));
    let rows = all(&history);
    let top = &rows[0];
    assert_eq!(top.commit.parents.len(), 3);
    assert_eq!(top.cell.parents.len(), 3);
    let named: Vec<_> = top
        .commit
        .refs
        .iter()
        .map(|r| (r.kind, r.name.as_str()))
        .collect();
    assert_eq!(named, [(RefKind::Head, "main"), (RefKind::Tag, "v1")]);
    // Every line that goes down is met by the row below it.
    for pair in rows.windows(2) {
        let (above, below) = (&pair[0].cell, &pair[1].cell);
        let mut down: Vec<_> = above
            .through
            .iter()
            .chain(&above.parents)
            .copied()
            .collect();
        let mut up = below.through.clone();
        if below.joined {
            up.push((below.node, below.colour));
        }
        for lines in [&mut down, &mut up] {
            lines.sort_unstable();
            lines.dedup();
        }
        assert_eq!(down, up);
    }
}

#[tokio::test]
async fn a_folder_with_no_commits_is_empty_and_one_with_no_repository_says_so() {
    let repo = Repo::new("unborn");
    let page = History::new(repo.path())
        .open(Scope::All)
        .await
        .expect("read");
    assert_eq!((page.loaded, page.ended), (0, true));

    let bare = std::env::temp_dir().join(format!("viv-git-none-{}", std::process::id()));
    std::fs::create_dir_all(&bare).expect("a folder");
    let said = History::new(&bare).open(Scope::All).await;
    std::fs::remove_dir_all(&bare).expect("gone");
    assert_eq!(said, Err(GitError::NotARepository));
}

#[tokio::test]
async fn a_detached_head_is_listed_and_a_scope_keeps_to_its_branch() {
    let repo = Repo::new("scopes");
    let first = repo.commit("a", "1", "Start");
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.commit("b", "1", "Side");
    repo.git(&["checkout", "-q", &first]);
    repo.commit("c", "1", "On no branch");
    let history = History::new(repo.path());

    history.open(Scope::All).await.expect("all");
    assert_eq!(subjects(&history), ["On no branch", "Side", "Start"]);
    let head = &all(&history)[0].commit.refs[0];
    assert_eq!((head.kind, head.name.as_str()), (RefKind::Head, "HEAD"));
    history.open(Scope::Current).await.expect("current");
    assert_eq!(subjects(&history), ["On no branch", "Start"]);
    let side = Scope::Ref("refs/heads/side".into());
    history.open(side).await.expect("side");
    assert_eq!(subjects(&history), ["Side", "Start"]);
    assert!(history.open(Scope::Ref("--output=x".into())).await.is_err());
    // What was shown stays.
    assert_eq!(subjects(&history), ["Side", "Start"]);
}

#[tokio::test]
async fn looking_again_notices_every_kind_of_move_and_nothing_else() {
    let repo = Repo::new("moves");
    repo.commit("a", "1", "Start");
    let history = History::new(repo.path());
    let mut version = history.open(Scope::All).await.expect("read").version;
    for look in ["first", "second"] {
        assert_eq!(history.refresh().await.expect(look).version, version);
    }
    repo.write("a", "changed, not committed");
    assert_eq!(history.refresh().await.expect("dirty").version, version);
    for step in [
        &["branch", "side"][..],
        &["checkout", "-q", "side"],
        &["tag", "v1"],
        &["commit", "-q", "-a", "-m", "Second"],
        &["checkout", "-q", "--detach"],
    ] {
        repo.git(step);
        let now = history.refresh().await.expect("look").version;
        assert!(now > version, "{step:?}");
        version = now;
        assert_eq!(history.refresh().await.expect("look").version, version);
    }
    let listed = history.listed();
    assert_eq!(listed.len(), 3);
    assert!(listed.iter().any(|l| l.full == "refs/tags/v1"));
}

/// Many commits, quickly.
fn many(repo: &Repo, count: usize) {
    use std::io::Write as _;
    let mut child = repo
        .command(&["fast-import", "--quiet"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("git runs");
    let mut pipe = child.stdin.take().expect("a pipe");
    for at in 1..=count {
        let words = format!("Commit {at}");
        write!(
            pipe,
            "commit refs/heads/main\ncommitter Ann <ann@example.com> {} +0000\ndata {}\n{words}\n\n",
            1_770_000_000 + at,
            words.len()
        )
        .expect("written");
    }
    drop(pipe);
    assert!(child.wait().expect("ended").success());
}

#[tokio::test]
async fn reading_more_adds_older_commits_once_and_starts_over_when_history_moved() {
    let repo = Repo::new("pages");
    let count = FIRST + MORE + 50;
    many(&repo, count);
    let history = History::new(repo.path());
    let first = history.open(Scope::All).await.expect("first");
    assert_eq!((first.loaded, first.ended), (FIRST, false));
    assert_eq!(history.search("commit 1950").await.shown, 0);

    let second = history.more().await.expect("second");
    assert_eq!((second.loaded, second.ended), (FIRST + MORE, false));
    // A search goes on into what was read after it.
    assert!(second.shown > 0);
    let last = history.rows(second.shown - 1, 5);
    assert_eq!(last.len(), 1);
    assert_eq!(history.place(&last[0].commit.oid), Some(second.shown - 1));
    assert_eq!(history.search("").await.shown, FIRST + MORE);

    // A new commit pushes everything down one: nothing is listed twice or missed.
    repo.git(&["reset", "-q"]);
    repo.commit("new", "1", "Newest");
    let third = history.more().await.expect("third");
    assert_eq!((third.loaded, third.ended), (count + 1, true));
    assert!(third.version > second.version);
    let rows = all(&history);
    assert_eq!(rows[0].commit.subject, "Newest");
    let mut ids: Vec<_> = rows.iter().map(|r| &r.commit.oid).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count + 1);
    assert_eq!(history.more().await.expect("the end"), third);
}

#[tokio::test]
async fn a_search_needs_every_word_and_knows_authors_branches_and_days() {
    let repo = Repo::new("search");
    let oid = repo.commit("a", "1", "Fix the login page");
    repo.git(&["checkout", "-q", "-b", "topic/login"]);
    repo.commit("a", "2", "Add a Button");
    let history = History::new(repo.path());
    history.open(Scope::All).await.expect("read");
    for (typed, found) in [
        ("login page", "Fix the login page"),
        ("BUTTON", "Add a Button"),
        ("login", "Add a Button, Fix the login page"),
        ("login nothing", ""),
        (&oid[..8], "Fix the login page"),
        ("author:ann button", "Add a Button"),
        ("author:bob", ""),
        ("branch:topic", "Add a Button"),
        ("after:2026-02-02", "Add a Button, Fix the login page"),
        ("before:2026-02", ""),
        ("", "Add a Button, Fix the login page"),
    ] {
        let extent = history.search(typed).await;
        assert_eq!(subjects(&history).join(", "), found, "{typed}");
        assert_eq!((extent.shown, extent.loaded), (all(&history).len(), 2));
    }
}
