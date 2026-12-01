use std::path::{Path, PathBuf};

use vivianne_core::{Message, Role};

use super::*;
use crate::edits::{Content, Entry, Limits};

fn git(dir: &Path, args: &[&str]) {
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
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(done.status.success(), "{args:?}");
}

/// A repository with one file already changed and not committed, and a recording of it.
fn set(name: &str) -> (PathBuf, Recording) {
    let base = std::env::temp_dir().join(format!("viv-edits-r-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("work");
    std::fs::create_dir_all(&dir).expect("made");
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("a.txt"), "one\n").expect("written");
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "first"]);
    std::fs::write(dir.join("a.txt"), "dirty before the history\n").expect("written");
    let project = Project::open_at(&dir, base.join("history"), Limits::default()).expect("opens");
    (dir.clone(), Recording::of(project, dir))
}

fn entries(recording: &Recording) -> Vec<Entry> {
    recording.project().expect("opens").entries().expect("read")
}

fn origin() -> Origin {
    origin_of(
        Some("t1".to_owned()),
        &[Message::new(Role::User, "\n  Fix the parser  \nand more")],
    )
}

#[test]
fn the_message_is_kept_as_its_first_line() {
    let made = origin();
    assert_eq!((made.thread.as_deref(), made.turn), (Some("t1"), Some(1)));
    assert_eq!(made.prompt.as_deref(), Some("Fix the parser"));
}

#[tokio::test]
async fn what_was_dirty_before_history_began_is_not_put_down_to_the_first_run() {
    let (dir, recording) = set("first");
    let running = recording.begin().await;
    recording.sweep(&origin()).await;
    assert_eq!(entries(&recording), []);
    std::fs::write(dir.join("b.txt"), "made by a command\n").expect("written");
    recording.sweep(&origin()).await;
    drop(running);
    let made = entries(&recording);
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(
        (made[0].path.as_str(), made[0].source),
        ("b.txt", Source::Run)
    );
    assert_eq!(made[0].origin.thread.as_deref(), Some("t1"));
}

#[tokio::test]
async fn a_tool_edit_is_the_threads_and_an_edit_between_runs_is_outside() {
    let (dir, recording) = set("tool");
    drop(recording.begin().await);
    let paths = ["a.txt".to_owned()];
    std::fs::write(dir.join("a.txt"), "person\n").expect("written");
    let running = recording.begin().await;
    recording.before(&paths).await;
    std::fs::write(dir.join("a.txt"), "agent\n").expect("written");
    recording.after(&paths, &origin()).await;
    drop(running);
    let made: Vec<_> = entries(&recording).iter().map(|e| e.source).collect();
    assert_eq!(made, [Source::Outside, Source::Tool]);
    assert!(matches!(
        entries(&recording)[1].before,
        Content::Stored { .. }
    ));
}

#[tokio::test]
async fn with_two_runs_in_a_folder_a_found_change_is_nobodys() {
    let (dir, recording) = set("two");
    let first = recording.begin().await;
    let second = recording.begin().await;
    std::fs::write(dir.join("c.txt"), "who\n").expect("written");
    recording.sweep(&origin()).await;
    drop((first, second));
    let made = entries(&recording);
    assert_eq!(
        (made[0].source, made[0].origin.thread.as_deref()),
        (Source::Unclear, None)
    );
}
