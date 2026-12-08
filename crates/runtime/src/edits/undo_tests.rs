use std::path::PathBuf;

use super::*;
use crate::edits::attribution::Seen;
use crate::edits::{Limits, Origin, Project};

/// A folder with a history, and a thread's tool edits made to its files.
struct Folder {
    dir: PathBuf,
    recording: Recording,
}

fn folder(name: &str) -> Folder {
    let base = std::env::temp_dir().join(format!("viv-edits-u-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("work");
    std::fs::create_dir_all(&dir).expect("made");
    let project = Project::open_at(&dir, base.join("history"), Limits::default()).expect("opens");
    Folder {
        dir: dir.clone(),
        recording: Recording::of(project, dir),
    }
}

impl Folder {
    /// What a file tool does: `text` is the new content, `None` deletes the file.
    fn tool(&self, name: &str, text: Option<&str>, turn: u64) {
        let project = self.recording.project().expect("opens");
        let path = self.dir.join(name);
        project.before(&path).expect("before");
        match text {
            Some(text) => {
                std::fs::create_dir_all(path.parent().expect("parent")).expect("made");
                std::fs::write(&path, text).expect("written");
            }
            None => std::fs::remove_file(&path).expect("removed"),
        }
        let origin = Origin {
            thread: Some("t".into()),
            turn: Some(turn),
            prompt: None,
        };
        project
            .observe(&path, Seen::Tool, &origin)
            .expect("observed");
    }

    /// One turn that changes two files, so nothing found in between splits its moment.
    fn tool_both(&self, (a, a_text): (&str, &str), (b, b_text): (&str, &str), turn: u64) {
        let project = self.recording.project().expect("opens");
        let origin = Origin {
            thread: Some("t".into()),
            turn: Some(turn),
            prompt: None,
        };
        for name in [a, b] {
            project.before(&self.dir.join(name)).expect("before");
        }
        for (name, text) in [(a, a_text), (b, b_text)] {
            std::fs::write(self.dir.join(name), text).expect("written");
            project
                .observe(&self.dir.join(name), Seen::Tool, &origin)
                .expect("observed");
        }
    }

    fn moments(&self) -> Vec<Moment> {
        self.recording
            .moments_since(None, 20)
            .expect("reads")
            .expect("there")
            .moments
    }

    fn text(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.join(name)).ok()
    }
}

#[test]
fn a_modified_file_gets_its_old_content_back_and_the_undo_is_in_the_timeline() {
    let f = folder("modified");
    std::fs::write(f.dir.join("a.txt"), "one\n").expect("written");
    f.tool("a.txt", Some("two\n"), 1);
    let moment = f.moments().remove(0);
    let done = f.recording.undo(&moment.files[0]).expect("undone");
    assert_eq!(
        done,
        Undone {
            path: "a.txt".into(),
            did: Did::Restored
        }
    );
    assert_eq!(f.text("a.txt").as_deref(), Some("one\n"));
    let newest = f.moments().remove(0);
    assert_eq!(newest.source, crate::edits::Source::Outside);
    assert_eq!(newest.origin.thread, None);
    assert_eq!(newest.files[0].path, "a.txt");
    // A second undo of the same moment finds the file changed from what that moment left.
    assert_eq!(
        f.recording.undo(&moment.files[0]),
        Err(UndoRefused::ChangedSince)
    );
}

#[test]
fn a_created_file_is_deleted_and_a_deleted_one_is_made_again() {
    let f = folder("created");
    f.tool("new/b.txt", Some("fresh\n"), 1);
    let moment = f.moments().remove(0);
    let done = f.recording.undo(&moment.files[0]).expect("undone");
    assert_eq!(done.did, Did::Removed);
    assert!(f.text("new/b.txt").is_none());

    std::fs::write(f.dir.join("c.txt"), "kept\n").expect("written");
    f.tool("c.txt", None, 2);
    let moment = f
        .moments()
        .into_iter()
        .find(|m| m.origin.turn == Some(2))
        .expect("moment");
    let done = f.recording.undo(&moment.files[0]).expect("undone");
    assert_eq!(done.did, Did::Recreated);
    assert_eq!(f.text("c.txt").as_deref(), Some("kept\n"));
}

#[test]
fn a_file_changed_afterwards_is_refused_and_left_alone() {
    let f = folder("later");
    std::fs::write(f.dir.join("a.txt"), "one\n").expect("written");
    f.tool("a.txt", Some("two\n"), 1);
    let moment = f.moments().remove(0);
    std::fs::write(f.dir.join("a.txt"), "three\n").expect("written");
    let refused = f.recording.undo(&moment.files[0]).expect_err("refused");
    assert_eq!(refused, UndoRefused::ChangedSince);
    assert!(refused.to_string().contains("changed after"));
    assert_eq!(f.text("a.txt").as_deref(), Some("three\n"));
}

#[test]
fn what_was_not_kept_is_refused() {
    let f = folder("binary");
    std::fs::write(f.dir.join("a.bin"), [0u8, 1, 2]).expect("written");
    f.tool("a.bin", Some("text\n"), 1);
    let moment = f.moments().remove(0);
    assert_eq!(
        f.recording.undo(&moment.files[0]),
        Err(UndoRefused::NotKept)
    );
    assert_eq!(f.text("a.bin").as_deref(), Some("text\n"));
}

#[test]
fn a_path_outside_the_project_is_refused() {
    let f = folder("outside");
    std::fs::write(f.dir.join("a.txt"), "one\n").expect("written");
    f.tool("a.txt", Some("two\n"), 1);
    let mut file = f.moments().remove(0).files.remove(0);
    let outside = f.dir.parent().expect("parent").join("escaped.txt");
    std::fs::write(&outside, "two\n").expect("written");
    file.path = "../escaped.txt".into();
    assert_eq!(f.recording.undo(&file), Err(UndoRefused::OutsideProject));
    assert_eq!(std::fs::read_to_string(outside).expect("read"), "two\n");
}

#[test]
fn a_file_that_became_a_link_is_refused() {
    let f = folder("link");
    std::fs::write(f.dir.join("a.txt"), "one\n").expect("written");
    f.tool("a.txt", Some("two\n"), 1);
    let moment = f.moments().remove(0);
    let target = f.dir.parent().expect("parent").join("target.txt");
    std::fs::write(&target, "two\n").expect("written");
    std::fs::remove_file(f.dir.join("a.txt")).expect("removed");
    // Making a link may be refused to an ordinary Windows user; then there is nothing to check.
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&target, f.dir.join("a.txt")).is_ok();
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(&target, f.dir.join("a.txt")).is_ok();
    if made {
        assert_eq!(
            f.recording.undo(&moment.files[0]),
            Err(UndoRefused::OutsideProject)
        );
        assert_eq!(std::fs::read_to_string(target).expect("read"), "two\n");
    }
}

#[test]
fn undoing_a_moment_goes_on_past_a_refused_file() {
    let f = folder("partial");
    std::fs::write(f.dir.join("a.txt"), "a1\n").expect("written");
    std::fs::write(f.dir.join("b.txt"), "b1\n").expect("written");
    f.tool_both(("a.txt", "a2\n"), ("b.txt", "b2\n"), 1);
    let moment = f.moments().remove(0);
    assert_eq!(moment.files.len(), 2);
    std::fs::write(f.dir.join("a.txt"), "a3\n").expect("written");
    let answers = f.recording.undo_moment(&moment);
    let seen: Vec<_> = answers
        .iter()
        .map(|(path, done)| (path.as_str(), done.is_ok()))
        .collect();
    assert_eq!(seen, [("a.txt", false), ("b.txt", true)]);
    assert_eq!(f.text("a.txt").as_deref(), Some("a3\n"));
    assert_eq!(f.text("b.txt").as_deref(), Some("b1\n"));
}

// Going back as a plan: look first, choose, then only the chosen files are written.

#[test]
fn a_plan_lists_each_file_since_a_turn_and_says_what_would_happen() {
    let f = folder("plan-list");
    f.tool("old.txt", Some("kept\n"), 1);
    f.tool("a.txt", Some("one\n"), 2);
    f.tool("a.txt", Some("one\ntwo\n"), 3);
    f.tool("new.txt", Some("fresh\n"), 3);
    let plan = f.recording.plan_since("t", 2).expect("plans");
    let names: Vec<&str> = plan.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(names, ["a.txt", "new.txt"], "turn 1 is before the cut");
    assert_eq!(plan[0].kind, crate::edits::Kind::Added);
    assert_eq!(plan[0].changes, 2);
    assert!(plan.iter().all(|p| p.blocked.is_none()));
    assert_eq!(f.recording.newest_turn("t").expect("reads"), Some(3));
}

#[test]
fn only_the_ticked_files_are_put_back_and_the_rest_are_left() {
    let f = folder("plan-pick");
    f.tool("a.txt", Some("v1\n"), 1);
    f.tool("a.txt", Some("v2\n"), 2);
    f.tool("b.txt", Some("b\n"), 2);
    let steps = f.recording.undo_paths_since("t", 1, &["a.txt".to_owned()]);
    assert!(steps.iter().all(|s| s.result.is_ok()));
    assert_eq!(
        f.text("a.txt"),
        None,
        "a was created at turn 1, so it is gone"
    );
    assert_eq!(f.text("b.txt").as_deref(), Some("b\n"), "b was not ticked");
}

#[test]
fn a_file_changed_since_is_blocked_in_the_plan_and_refused_when_asked() {
    let f = folder("plan-blocked");
    f.tool("a.txt", Some("mine\n"), 1);
    std::fs::write(f.dir.join("a.txt"), "edited by hand\n").expect("written");
    let plan = f.recording.plan_since("t", 1).expect("plans");
    assert_eq!(plan[0].blocked, Some(UndoRefused::ChangedSince));
    let steps = f.recording.undo_paths_since("t", 1, &["a.txt".to_owned()]);
    assert_eq!(steps[0].result, Err(UndoRefused::ChangedSince));
    assert_eq!(f.text("a.txt").as_deref(), Some("edited by hand\n"));
}

#[test]
fn the_diff_is_what_the_thread_changed_and_a_path_it_never_touched_has_none() {
    let f = folder("plan-diff");
    f.tool("a.txt", Some("one\n"), 1);
    f.tool("a.txt", Some("two\n"), 2);
    let diff = f.recording.diff_since("t", 1, "a.txt").expect("diff");
    assert!(diff.contains("+two") && !diff.contains("-one"), "{diff}");
    assert!(f.recording.diff_since("t", 1, "other.txt").is_err());
}
