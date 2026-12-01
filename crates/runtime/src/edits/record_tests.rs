use std::path::{Path, PathBuf};

use vivianne_core::{Message, Role};

use super::*;
use crate::edits::{Content, Entry, Limits, Source};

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

fn typed(text: &str) -> Vec<Message> {
    vec![Message::new(Role::User, text)]
}

#[tokio::test]
async fn a_turn_puts_a_file_tools_change_and_a_commands_down_to_its_message() {
    let (dir, recording) = set("turn");
    let turn = recording.turn(Some("t1".to_owned()), &typed("Do it")).await;
    let args = serde_json::json!({ "path": "a.txt" });
    turn.around("write", &args, async {
        std::fs::write(dir.join("a.txt"), "tool\n").expect("written");
    })
    .await;
    turn.around("shell", &serde_json::json!({}), async {
        std::fs::write(dir.join("s.txt"), "command\n").expect("written");
    })
    .await;
    turn.finish().await;
    let made = entries(&recording);
    let said: Vec<_> = made
        .iter()
        .map(|e| (e.path.as_str(), e.source, e.origin.prompt.as_deref()))
        .collect();
    assert_eq!(
        said,
        [
            ("a.txt", Source::Tool, Some("Do it")),
            ("s.txt", Source::Run, Some("Do it")),
        ]
    );
    assert!(!recording.is_running());
}

#[tokio::test]
async fn an_agent_built_inside_a_tool_call_records_into_the_same_message() {
    let (dir, recording) = set("child");
    let turn = recording
        .turn(Some("t1".to_owned()), &typed("Parent"))
        .await;
    turn.around("agent", &serde_json::json!({}), async {
        let child = current().expect("recording");
        let inner = child.turn(Some("sub".to_owned()), &typed("Child")).await;
        let args = serde_json::json!({ "path": "c.txt" });
        inner
            .around("write", &args, async {
                std::fs::write(dir.join("c.txt"), "by the child\n").expect("written");
            })
            .await;
        inner.finish().await;
        assert!(recording.is_running(), "the parent's run goes on");
    })
    .await;
    turn.finish().await;
    let made = entries(&recording);
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(
        (
            made[0].origin.thread.as_deref(),
            made[0].origin.prompt.as_deref()
        ),
        (Some("t1"), Some("Parent"))
    );
}

#[tokio::test]
async fn a_turn_dropped_unfinished_still_takes_in_what_it_changed() {
    let (dir, recording) = set("dropped");
    let turn = recording
        .turn(Some("t1".to_owned()), &typed("Stop me"))
        .await;
    std::fs::write(dir.join("d.txt"), "half done\n").expect("written");
    drop(turn);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while recording.is_running() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let made = entries(&recording);
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(made[0].origin.thread.as_deref(), Some("t1"));
}

/// Two recorders of one history on disk stand for two processes: the app and `viv`, say.
#[tokio::test]
async fn another_processes_run_in_the_folder_is_seen() {
    let (dir, app) = set("processes");
    let history = dir.parent().expect("base").join("history");
    let other = Project::open_at(&dir, history, Limits::default()).expect("opens");
    let cli = Recording::of(other, dir.clone());
    let theirs = cli.turn(Some("cli".to_owned()), &typed("Theirs")).await;
    assert!(app.is_running(), "the watcher must stay quiet");
    let ours = app.turn(Some("app".to_owned()), &typed("Ours")).await;
    std::fs::write(dir.join("w.txt"), "whose\n").expect("written");
    ours.finish().await;
    theirs.finish().await;
    assert!(!app.is_running());
    let made = entries(&app);
    assert_eq!(
        (made[0].source, made[0].origin.thread.as_deref()),
        (Source::Unclear, None)
    );
}

#[tokio::test]
async fn a_subagent_still_at_work_keeps_the_folder_busy_and_counts_with_its_parent() {
    let (dir, recording) = set("background");
    let turn = recording
        .turn(Some("t1".to_owned()), &typed("Parent"))
        .await;
    let mut kept = None;
    turn.around("agent", &serde_json::json!({}), async {
        let child = current().expect("recording");
        kept = Some(child.turn(Some("sub".to_owned()), &typed("Child")).await);
    })
    .await;
    turn.finish().await;
    let child = kept.expect("started");
    assert!(recording.is_running());
    std::fs::write(dir.join("late.txt"), "after the parent\n").expect("written");
    child.finish().await;
    let made = entries(&recording);
    assert_eq!(
        (made[0].source, made[0].origin.prompt.as_deref()),
        (Source::Run, Some("Parent"))
    );
    assert!(!recording.is_running());
}

#[tokio::test]
async fn the_history_is_given_again_only_when_there_is_more_and_a_change_has_its_diff() {
    let (dir, recording) = set("read");
    let empty = recording
        .moments_since(None, 10)
        .expect("read")
        .expect("first look");
    assert_eq!((empty.moments.len(), empty.upto), (0, 0));
    assert_eq!(recording.moments_since(Some(empty.upto), 10), Ok(None));
    let turn = recording.turn(Some("t1".to_owned()), &typed("Add")).await;
    std::fs::write(dir.join("n.txt"), "new\n").expect("written");
    turn.finish().await;
    let now = recording
        .moments_since(Some(empty.upto), 10)
        .expect("read")
        .expect("more");
    let diff = recording.diff(&now.moments[0].files[0]).expect("a diff");
    assert!(diff.contains("+new\n"), "{diff}");
    assert_eq!(recording.moments_since(Some(now.upto), 10), Ok(None));
}

#[test]
fn only_an_error_that_may_pass_is_tried_again() {
    use crate::edits::store::Error;
    assert!(!lasting(&Error::Io(std::io::Error::other("held"))));
    for settled in [
        Error::Refused("too broad"),
        Error::Newer(9),
        Error::Damaged("header".to_owned()),
    ] {
        assert!(lasting(&settled), "{settled}");
    }
}
