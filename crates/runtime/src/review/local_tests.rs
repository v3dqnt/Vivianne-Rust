use std::process::Command;

use super::*;
use crate::review::store::Outcome;

fn run(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
        .args(args)
        .current_dir(dir)
        .output()
        .is_ok_and(|o| o.status.success());
    assert!(ok, "git {args:?}");
}

fn repo() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-local-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    run(&dir, &["init", "-q"]);
    std::fs::write(dir.join("a.rs"), "fn a() {}\n").unwrap();
    run(&dir, &["add", "."]);
    run(&dir, &["commit", "-q", "-m", "first"]);
    dir
}

#[test]
fn the_fingerprint_of_a_text_is_steady_and_a_change_changes_it() {
    assert_eq!(fingerprint("abc"), fingerprint("abc"));
    assert_ne!(fingerprint("abc"), fingerprint("abd"));
    assert_eq!(fingerprint(""), "cbf29ce484222325");
}

#[tokio::test]
async fn a_secrets_file_that_is_new_is_never_read_or_shown_but_its_change_is_noticed() {
    let dir = repo();
    std::fs::write(dir.join("a.rs"), "fn a() { 1 }\n").unwrap();
    std::fs::write(dir.join("new.rs"), "fn b() {}\n").unwrap();
    std::fs::write(dir.join(".env"), "TOKEN=hunter2-very-secret\n").unwrap();
    let root = dir.display().to_string();
    let (pull, cut, marks) = prepare(&dir, &[]).await.unwrap();
    assert!(pull.local);
    assert!(cut.diff.contains("fn b()") && cut.diff.contains("fn a() { 1 }"));
    assert!(!cut.diff.contains("hunter2"), "{}", cut.diff);
    assert_eq!(cut.left_out, [".env"]);
    assert_eq!(
        marks.keys().cloned().collect::<Vec<_>>(),
        ["a.rs", "new.rs"]
    );
    // Only the ticked files are read.
    let (_, only, picked) = prepare(&dir, &["new.rs".to_owned()]).await.unwrap();
    assert!(only.diff.contains("fn b()") && !only.diff.contains("fn a()"));
    assert_eq!(picked.len(), 1);
    // Editing a file changes its fingerprint, so its findings are out of date.
    let before = super::marks(&root).await.unwrap();
    std::fs::write(dir.join("new.rs"), "fn b() { 2 }\n").unwrap();
    let after = super::marks(&root).await.unwrap();
    let review = Review {
        head: String::new(),
        reviewer: crate::source_control::settings::Pick {
            provider: "p".into(),
            model: "m".into(),
        },
        thread: "t".into(),
        at: 0,
        left_out: Vec::new(),
        files: before,
        outcome: Outcome::Findings(Vec::new()),
    };
    assert_eq!(out_of_date(&review, &after), ["new.rs"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn nothing_uncommitted_is_said_plainly() {
    let dir = repo();
    let said = prepare(&dir, &[]).await.err().unwrap_or_default();
    assert_eq!(said, "There is nothing uncommitted to review.");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_working_tree_is_kept_apart_from_pull_requests() {
    let one = pull_ref(Path::new("C:\\Work\\App"));
    assert!(one.repo.starts_with("local:c:/work/app") && one.number == 0);
}
