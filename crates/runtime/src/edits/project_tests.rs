use std::path::{Path, PathBuf};

use super::*;

struct Repo {
    dir: PathBuf,
    history: PathBuf,
}

impl Repo {
    fn new(name: &str) -> Self {
        let base = std::env::temp_dir().join(format!("viv-edits-p-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("work");
        std::fs::create_dir_all(&dir).expect("made");
        let repo = Self {
            dir,
            history: base.join("history"),
        };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.write(".gitignore", "secret.env\n");
        repo.write("a.txt", "one\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "first"]);
        repo
    }

    fn git(&self, args: &[&str]) {
        let done = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.test",
                "-c",
                "core.autocrlf=false",
            ])
            .args(args)
            .current_dir(&self.dir)
            .output()
            .expect("git runs");
        assert!(done.status.success(), "{args:?}");
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("made");
        std::fs::write(&path, text).expect("written");
        path
    }

    fn open(&self) -> Project {
        Project::open_at(&self.dir, self.history.clone(), Limits::default()).expect("opens")
    }

    fn text(project: &Project, content: &Content) -> String {
        String::from_utf8(project.read(content).expect("kept")).expect("text")
    }
}

fn thread(name: &str) -> Origin {
    Origin {
        thread: Some(name.to_owned()),
        turn: Some(1),
        prompt: Some("do it".to_owned()),
    }
}

#[test]
fn a_tool_edit_of_a_committed_file_starts_from_the_commit() {
    let repo = Repo::new("tool");
    let project = repo.open();
    let path = repo.dir.join("a.txt");
    assert_eq!(
        project
            .observe(&path, Source::Outside, Origin::default())
            .expect("ok"),
        None
    );
    repo.write("a.txt", "two\n");
    let made = project
        .observe(&path, Source::Tool, thread("t"))
        .expect("ok")
        .expect("an entry");
    assert_eq!((made.path.as_str(), made.source), ("a.txt", Source::Tool));
    assert_eq!(Repo::text(&project, &made.before), "one\n");
    assert_eq!(Repo::text(&project, &made.after), "two\n");
}

#[test]
fn what_git_calls_unchanged_is_no_edit_unless_a_tool_made_it() {
    let repo = Repo::new("clean");
    let project = repo.open();
    repo.write("a.txt", "two\n");
    project.sweep(Source::Run, thread("t")).expect("swept");
    // A checkout puts the committed content back: not editing.
    repo.git(&["checkout", "-q", "--", "a.txt"]);
    assert_eq!(project.sweep(Source::Run, thread("t")).expect("swept"), []);
    let outside = project.observe(&repo.dir.join("a.txt"), Source::Outside, Origin::default());
    assert_eq!(outside.expect("ok"), None);
    // A tool that writes the committed content back did edit.
    repo.write("a.txt", "three\n");
    project.sweep(Source::Run, thread("t")).expect("swept");
    repo.write("a.txt", "one\n");
    let back = project.observe(&repo.dir.join("a.txt"), Source::Tool, thread("t"));
    assert!(back.expect("ok").is_some());
}

#[test]
fn after_a_checkout_the_next_edit_starts_from_what_was_checked_out() {
    let repo = Repo::new("back");
    let project = repo.open();
    repo.write("a.txt", "two\n");
    project.sweep(Source::Run, thread("t")).expect("swept");
    repo.git(&["checkout", "-q", "--", "a.txt"]);
    project.sweep(Source::Run, thread("t")).expect("swept");
    repo.write("a.txt", "three\n");
    let made = project.sweep(Source::Run, thread("t")).expect("swept");
    assert_eq!(Repo::text(&project, &made[0].before), "one\n");
}

#[test]
fn a_sweep_finds_new_changed_and_removed_files_and_never_ignored_ones() {
    let repo = Repo::new("sweep");
    let project = repo.open();
    repo.write("new/b.txt", "b\n");
    repo.write("secret.env", "KEY=1\n");
    std::fs::remove_file(repo.dir.join("a.txt")).expect("removed");
    let mut found: Vec<_> = project
        .sweep(Source::Run, thread("t"))
        .expect("swept")
        .into_iter()
        .map(|e| (e.path, e.after == Content::Absent))
        .collect();
    found.sort();
    assert_eq!(
        found,
        [("a.txt".to_owned(), true), ("new/b.txt".to_owned(), false)]
    );
    let secret = project.observe(&repo.dir.join("secret.env"), Source::Tool, thread("t"));
    assert_eq!(secret.expect("ok"), None);
    let kept: Vec<_> = std::fs::read_dir(repo.history.join("blobs"))
        .expect("blobs")
        .flatten()
        .collect();
    assert!(
        kept.iter()
            .all(|blob| std::fs::read(blob.path()).expect("read") != b"KEY=1\n")
    );
}

#[test]
fn a_change_made_between_two_tool_calls_is_not_the_agents() {
    let repo = Repo::new("gap");
    let project = repo.open();
    let path = repo.dir.join("a.txt");
    repo.write("a.txt", "agent\n");
    project
        .observe(&path, Source::Tool, thread("t"))
        .expect("ok");
    repo.write("a.txt", "person\n");
    // What a tool call does first: take in what is there before it changes anything.
    let gap = project
        .before(&path)
        .expect("ok")
        .expect("someone changed it");
    assert_eq!((gap.source, gap.origin.thread), (Source::Outside, None));
}

#[test]
fn a_path_outside_the_project_is_left_alone_and_worktrees_share_a_history() {
    let repo = Repo::new("keys");
    let project = repo.open();
    let elsewhere = std::env::temp_dir().join("viv-edits-elsewhere.txt");
    std::fs::write(&elsewhere, "x").expect("written");
    assert_eq!(
        project
            .observe(&elsewhere, Source::Tool, thread("t"))
            .expect("ok"),
        None
    );
    let second = repo.dir.parent().expect("base").join("second");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "other",
        second.to_str().expect("utf8"),
    ]);
    assert_eq!(key_of(&repo.dir), key_of(&second));
    assert_ne!(key_of(&repo.dir), key_of(Path::new(&std::env::temp_dir())));
}
