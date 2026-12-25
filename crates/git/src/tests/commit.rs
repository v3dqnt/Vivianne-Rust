use tokio_util::sync::CancellationToken;

use super::Repo;
use crate::history::History;
use crate::patch::{PatchAsk, patch};
use crate::refs::containing;

async fn diff(repo: &Repo, ask: PatchAsk) -> crate::Patch {
    patch(repo.path(), &ask, &CancellationToken::new())
        .await
        .expect("a diff")
}

#[tokio::test]
async fn a_commit_shows_its_message_people_and_files() {
    let repo = Repo::new("details");
    let root = repo.commit("old name.rs", "one\ntwo\nthree\nfour\n", "Start");
    repo.git(&["mv", "old name.rs", "new.rs"]);
    repo.write("p.png", b"\x89PNG\0\0\x01");
    repo.write("notes/ünï.md", "hi\n");
    repo.git(&["add", "-A"]);
    repo.git(&[
        "commit",
        "-q",
        "-m",
        "Move\n\nWhy it moved.\n\n- one",
        "--author=Bob <bob@example.com>",
    ]);
    let oid = repo.git(&["rev-parse", "HEAD"]);
    let history = History::new(repo.path());

    let read = history.details(&oid, 0).await.expect("details");
    assert_eq!(
        (read.subject.as_str(), read.body.as_str()),
        ("Move", "Why it moved.\n\n- one")
    );
    assert_eq!(
        (read.author.as_str(), read.committer.as_deref()),
        ("Bob", Some("Ann"))
    );
    let files: Vec<_> = read
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.mark, f.added))
        .collect();
    assert_eq!(
        files,
        [
            ("new.rs", 'R', Some(0)),
            ("notes/ünï.md", 'A', Some(1)),
            ("p.png", 'A', None)
        ]
    );

    // The first commit is shown against nothing.
    let first = history.details(&root, 0).await.expect("the first");
    assert_eq!((first.files[0].mark, first.files[0].added), ('A', Some(4)));
    let text = diff(
        &repo,
        PatchAsk {
            oid: root,
            path: "old name.rs".into(),
            ..PatchAsk::default()
        },
    )
    .await
    .text;
    assert!(
        text.starts_with("diff --git a/old name.rs b/old name.rs") && text.contains("+four"),
        "{text}"
    );
    let odd = diff(
        &repo,
        PatchAsk {
            oid,
            path: "notes/ünï.md".into(),
            ..PatchAsk::default()
        },
    )
    .await
    .text;
    assert!(odd.contains("b/notes/ünï.md"), "{odd}");
}

#[tokio::test]
async fn a_merge_is_compared_with_the_parent_asked_for() {
    let repo = Repo::new("parents");
    repo.commit("a", "1\n", "Start");
    repo.git(&["checkout", "-q", "-b", "side"]);
    let side = repo.commit("b", "1\n", "Side");
    repo.git(&["checkout", "-q", "main"]);
    let main = repo.commit("c", "1\n", "Main");
    repo.git(&["merge", "-q", "-m", "Merge", "side"]);
    let oid = repo.git(&["rev-parse", "HEAD"]);
    let history = History::new(repo.path());

    let first = history.details(&oid, 0).await.expect("first");
    assert_eq!(first.parents, [main, side.clone()]);
    assert_eq!(
        first
            .files
            .iter()
            .map(|f| f.path.as_str())
            .collect::<Vec<_>>(),
        ["b"]
    );
    let second = history.details(&oid, 1).await.expect("second");
    assert_eq!(
        second
            .files
            .iter()
            .map(|f| f.path.as_str())
            .collect::<Vec<_>>(),
        ["c"]
    );
    assert!(history.details(&oid, 2).await.is_err());
    let text = diff(
        &repo,
        PatchAsk {
            oid,
            path: "c".into(),
            parent: Some(side.clone()),
            ..PatchAsk::default()
        },
    )
    .await
    .text;
    assert!(text.contains("+++ b/c"), "{text}");

    let held = containing(repo.path(), &side, &CancellationToken::new())
        .await
        .expect("branches");
    assert_eq!(
        held.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        ["main", "side"]
    );
}

#[tokio::test]
async fn a_diff_is_of_one_file_even_where_its_name_became_a_folder_or_looks_like_a_pattern() {
    let repo = Repo::new("exact");
    repo.commit("name", "file\n", "Start");
    repo.git(&["rm", "-q", "name"]);
    repo.write("name/inside", "folder\n");
    repo.write("a[1].txt", "brackets\n");
    repo.write("a1.txt", "plain\n");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "A folder now"]);
    let oid = repo.git(&["rev-parse", "HEAD"]);
    let ask = |path: &str| PatchAsk {
        oid: oid.clone(),
        path: path.into(),
        ..PatchAsk::default()
    };
    let gone = diff(&repo, ask("name")).await.text;
    assert!(gone.contains("-file") && !gone.contains("folder"), "{gone}");
    let brackets = diff(&repo, ask("a[1].txt")).await.text;
    assert!(
        brackets.contains("+brackets") && !brackets.contains("+plain"),
        "{brackets}"
    );
    for outside in ["../secret", "/etc/passwd", ""] {
        assert!(
            patch(repo.path(), &ask(outside), &CancellationToken::new())
                .await
                .is_err(),
            "{outside}"
        );
    }
}

#[tokio::test]
async fn spaces_can_be_left_out_and_the_whole_file_shown() {
    let repo = Repo::new("options");
    let long = (0..60)
        .map(|n| format!("line {n}\n"))
        .collect::<Vec<_>>()
        .concat();
    repo.commit("a", &long, "Start");
    let oid = repo.commit("a", &long.replace("line 30\n", "  line   30\n"), "Spaces");
    let ask = PatchAsk {
        oid,
        path: "a".into(),
        ..PatchAsk::default()
    };
    let hunk = diff(&repo, ask.clone()).await.text;
    assert!(hunk.contains("+  line   30") && !hunk.contains("line 59"));
    assert!(
        diff(
            &repo,
            PatchAsk {
                whole: true,
                ..ask.clone()
            }
        )
        .await
        .text
        .contains("line 59")
    );
    assert!(
        !diff(
            &repo,
            PatchAsk {
                ignore_space: true,
                ..ask
            }
        )
        .await
        .text
        .contains("line 30")
    );
}

#[tokio::test]
async fn a_shallow_clone_does_not_pretend_a_commit_added_every_file() {
    let repo = Repo::new("deep");
    repo.commit("a", "1\n", "Start");
    let oid = repo.commit("b", "1\n", "Second");
    let copy = Repo::new("shallow");
    let from = format!(
        "file://{}",
        repo.path().to_string_lossy().replace('\\', "/")
    );
    copy.git(&["fetch", "-q", "--depth=1", &from, "main"]);
    copy.git(&["reset", "-q", "--hard", "FETCH_HEAD"]);
    let said = History::new(copy.path())
        .details(&oid, 0)
        .await
        .expect_err("no parent");
    assert!(
        said.to_string().contains("does not hold the commit before"),
        "{said}"
    );
}
