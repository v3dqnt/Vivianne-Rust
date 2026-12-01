use std::path::{Path, PathBuf};

use super::*;
use crate::edits::attribution::Seen;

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
        crate::edits::test_git(&self.dir, args);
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
            .observe(&path, Seen::Watched, &Origin::default())
            .expect("ok"),
        None
    );
    repo.write("a.txt", "two\n");
    let made = project
        .observe(&path, Seen::Tool, &thread("t"))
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
    project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
    // A checkout puts the committed content back: not editing.
    repo.git(&["checkout", "-q", "--", "a.txt"]);
    assert_eq!(
        project.sweep(Seen::DuringRun, &thread("t")).expect("swept"),
        []
    );
    let outside = project.observe(&repo.dir.join("a.txt"), Seen::Watched, &Origin::default());
    assert_eq!(outside.expect("ok"), None);
    // A tool that writes the committed content back did edit.
    repo.write("a.txt", "three\n");
    project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
    repo.write("a.txt", "one\n");
    let back = project.observe(&repo.dir.join("a.txt"), Seen::Tool, &thread("t"));
    assert!(back.expect("ok").is_some());
}

#[test]
fn after_a_checkout_the_next_edit_starts_from_what_was_checked_out() {
    let repo = Repo::new("back");
    let project = repo.open();
    repo.write("a.txt", "two\n");
    project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
    repo.git(&["checkout", "-q", "--", "a.txt"]);
    project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
    repo.write("a.txt", "three\n");
    let made = project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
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
        .sweep(Seen::DuringRun, &thread("t"))
        .expect("swept")
        .into_iter()
        .map(|e| (e.path, e.after == Content::Absent))
        .collect();
    found.sort();
    assert_eq!(
        found,
        [("a.txt".to_owned(), true), ("new/b.txt".to_owned(), false)]
    );
    let secret = project.observe(&repo.dir.join("secret.env"), Seen::Tool, &thread("t"));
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
        .observe(&path, Seen::Tool, &thread("t"))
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
            .observe(&elsewhere, Seen::Tool, &thread("t"))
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

/// Whether any kept content holds `secret`.
fn kept(history: &Path, secret: &str) -> bool {
    std::fs::read_dir(history.join("blobs"))
        .expect("blobs")
        .flatten()
        .any(|blob| {
            std::fs::read(blob.path())
                .is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(secret))
        })
}

#[test]
fn a_recorded_file_that_becomes_ignored_is_not_read_again() {
    let repo = Repo::new("ignored-later");
    let project = repo.open();
    repo.write("local.cfg", "plain\n");
    project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
    repo.write(".gitignore", "secret.env\nlocal.cfg\n");
    repo.write("local.cfg", "TOKEN-LATER\n");
    let made = project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
    assert!(made.iter().all(|e| e.path != "local.cfg"), "{made:?}");
    assert!(!kept(&repo.history, "TOKEN-LATER"));
}

/// A folder that is really somewhere else.
fn link(from: &Path, to: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, from).expect("linked");
    #[cfg(windows)]
    assert!(
        std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([from, to])
            .output()
            .expect("runs")
            .status
            .success()
    );
}

#[test]
fn a_linked_folder_is_never_read_through() {
    let repo = Repo::new("linked");
    let project = repo.open();
    let outside = repo.dir.parent().expect("base").join("outside");
    std::fs::create_dir_all(&outside).expect("made");
    std::fs::write(outside.join("key.txt"), "TOKEN-OUTSIDE\n").expect("written");
    link(&repo.dir.join("away"), &outside);
    project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
    let through = project.observe(&repo.dir.join("away/key.txt"), Seen::Tool, &thread("t"));
    assert_eq!(through.expect("ok"), None);
    assert!(!kept(&repo.history, "TOKEN-OUTSIDE"));
}

#[test]
fn a_repository_inside_the_project_is_left_to_its_own_rules() {
    let repo = Repo::new("nested");
    let project = repo.open();
    repo.write("sub/.gitignore", ".env\n");
    repo.write("sub/.env", "TOKEN-NESTED\n");
    let inner = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(repo.dir.join("sub"))
        .status()
        .expect("git runs");
    assert!(inner.success());
    let path = repo.dir.join("sub/.env");
    let made = project.observe(&path, Seen::Tool, &thread("t"));
    assert_eq!(made.expect("ok"), None);
    assert!(!kept(&repo.history, "TOKEN-NESTED"));
}

#[test]
fn a_plain_folder_keeps_no_secrets_and_not_its_own_history() {
    let base = std::env::temp_dir().join(format!("viv-edits-p-plain-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let history = base.join(".history");
    std::fs::create_dir_all(base.join(".ssh")).expect("made");
    let project = Project::open_at(&base, history.clone(), Limits::default()).expect("opens");
    for name in [
        ".env",
        "prod.env",
        ".ssh/config",
        "server.pem",
        ".history/log.jsonl",
    ] {
        std::fs::write(base.join(name), "TOKEN-PLAIN\n").ok();
        let made = project.observe(&base.join(name), Seen::Tool, &thread("t"));
        assert_eq!(made.expect("ok"), None, "{name}");
    }
    assert!(!kept(&history, "TOKEN-PLAIN"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_home_folder_and_what_holds_it_are_never_recorded() {
    let home = Path::new("/people/a");
    assert!(too_broad(home, Some(home)));
    assert!(too_broad(Path::new("/people"), Some(home)));
    assert!(too_broad(Path::new("/"), None));
    assert!(!too_broad(Path::new("/people/a/work"), Some(home)));
}

#[test]
fn a_sweep_past_its_most_takes_the_rest_next_time() {
    let repo = Repo::new("many");
    let mut project = repo.open();
    project.sweep_most = 2;
    for name in ["m1", "m2", "m3", "m4", "m5"] {
        repo.write(name, "x\n");
    }
    for expected in [2, 2, 1, 0] {
        let made = project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
        assert_eq!(made.len(), expected);
    }
}

/// Sets a file's time well in the past, so its stat can be trusted.
fn settled(path: &Path) -> std::time::SystemTime {
    let past = std::time::SystemTime::now() - std::time::Duration::from_mins(10);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("opens");
    file.set_modified(past).expect("set");
    past
}

#[test]
fn a_file_whose_size_and_time_have_not_changed_is_not_read_again_except_for_a_tool() {
    let repo = Repo::new("stat");
    let project = repo.open();
    let path = repo.write("s.txt", "one\n");
    let at = settled(&path);
    assert_eq!(
        project
            .sweep(Seen::DuringRun, &thread("t"))
            .expect("swept")
            .len(),
        1
    );
    repo.write("s.txt", "two\n");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("opens");
    file.set_modified(at).expect("set");
    drop(file);
    assert_eq!(
        project.sweep(Seen::DuringRun, &thread("t")).expect("swept"),
        []
    );
    let seen = project.observe(&path, Seen::Tool, &thread("t"));
    assert!(seen.expect("ok").is_some());
}

#[test]
fn without_git_a_sweep_still_finds_what_a_command_changed() {
    let base = std::env::temp_dir().join(format!("viv-edits-p-walk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("work");
    std::fs::create_dir_all(dir.join("node_modules")).expect("made");
    std::fs::write(dir.join("there.txt"), "before\n").expect("written");
    std::fs::write(dir.join("gone.txt"), "going\n").expect("written");
    let project = Project::open_at(&dir, base.join("history"), Limits::default()).expect("opens");
    assert_eq!(
        project.sweep(Seen::DuringRun, &thread("t")).expect("swept"),
        []
    );
    std::fs::write(dir.join("there.txt"), "after the command\n").expect("written");
    std::fs::remove_file(dir.join("gone.txt")).expect("removed");
    std::fs::write(dir.join("node_modules/x.js"), "skipped").expect("written");
    let mut made = project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
    made.sort_by(|a, b| a.path.cmp(&b.path));
    let said: Vec<_> = made
        .iter()
        .map(|e| (e.path.as_str(), e.after == Content::Absent))
        .collect();
    assert_eq!(said, [("gone.txt", true), ("there.txt", false)]);
    assert_eq!(Repo::text(&project, &made[1].before), "before\n");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn until_a_plain_folder_is_all_noted_an_unknown_file_is_not_called_new() {
    let base = std::env::temp_dir().join(format!("viv-edits-p-cut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (dir, history) = (base.join("work"), base.join("history"));
    std::fs::create_dir_all(&dir).expect("made");
    let open = || Project::open_at(&dir, history.clone(), Limits::default()).expect("opens");
    drop(open());
    // As if the noting had been cut short: no marker, and a file nothing is known of.
    std::fs::remove_file(history.join("noted")).expect("marked");
    let mut project = open();
    assert!(history.join("noted").exists(), "done again, and finished");
    project.all_noted = false;
    std::fs::write(dir.join("unknown.txt"), "there all along\n").expect("written");
    assert_eq!(
        project.sweep(Seen::DuringRun, &thread("t")).expect("swept"),
        []
    );
    std::fs::write(dir.join("unknown.txt"), "changed since\n").expect("written");
    let made = project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
    assert_eq!(Repo::text(&project, &made[0].before), "there all along\n");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn only_a_folder_with_known_files_is_one_to_ask_after() {
    let repo = Repo::new("under");
    let project = repo.open();
    repo.write("kept/a.txt", "a\n");
    project.sweep(Seen::DuringRun, &thread("t")).expect("swept");
    assert!(project.knows_under(&project.root.join("kept")));
    assert!(!project.knows_under(&project.root.join("kept/a.txt")));
    assert!(!project.knows_under(&project.root.join("save.tmp")));
}
