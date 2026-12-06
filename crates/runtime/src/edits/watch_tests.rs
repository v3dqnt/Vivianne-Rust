use std::path::Path;
use std::time::{Duration, Instant};

use super::*;
use crate::edits::{Limits, Project, Source};

#[test]
fn gits_folder_and_build_output_are_dropped_unread() {
    let root = Path::new("/work");
    for kept in ["/work/a.rs", "/work/src/targets.rs", "/work/.github/ci.yml"] {
        assert!(wanted(root, Path::new(kept)), "{kept}");
    }
    for dropped in [
        "/work/.git/index",
        "/work/target/debug/x",
        "/work/web/node_modules/a/b.js",
        "/elsewhere/a.rs",
    ] {
        assert!(!wanted(root, Path::new(dropped)), "{dropped}");
    }
}

#[test]
fn paths_wait_until_the_folder_is_quiet_and_come_once() {
    let mut pending = Pending::default();
    let start = Instant::now();
    pending.add("a".into(), start);
    pending.add("a".into(), start + QUIET / 2);
    pending.add("b".into(), start + QUIET / 2);
    assert_eq!(pending.ready(start + QUIET), None, "still being written");
    let ready = pending.ready(start + QUIET * 2).expect("quiet");
    assert_eq!(ready, [PathBuf::from("a"), PathBuf::from("b")]);
    assert_eq!(pending.ready(start + QUIET * 3), None);
}

#[test]
fn a_file_changed_in_a_watched_folder_is_recorded_as_outside() {
    let base = std::env::temp_dir().join(format!("viv-edits-w-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("work");
    std::fs::create_dir_all(&dir).expect("made");
    let project = Project::open_at(&dir, base.join("history"), Limits::default()).expect("opens");
    let recording = Recording::of(project, dir.clone());
    let watching = recording.watch().expect("watches");
    // Watching is set up on its own thread.
    std::thread::sleep(Duration::from_millis(1500));
    std::fs::write(dir.join("a.txt"), "typed by a person\n").expect("written");
    let entries = || recording.project().expect("opens").entries().expect("read");
    let until = Instant::now() + Duration::from_secs(15);
    while entries().is_empty() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
    let made = entries();
    drop(watching);
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(
        (made[0].path.as_str(), made[0].source),
        ("a.txt", Source::Outside)
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_folder_that_never_goes_quiet_is_still_read() {
    let mut pending = Pending::default();
    let start = Instant::now();
    let mut now = start;
    while now < start + LONGEST {
        pending.add("log".into(), now);
        assert_eq!(pending.ready(now), None);
        now += QUIET / 2;
    }
    pending.add("log".into(), now);
    assert_eq!(pending.ready(now), Some(vec![PathBuf::from("log")]));
}
