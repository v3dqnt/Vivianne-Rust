//! Tests for `checkpoints.rs`.

use super::*;

fn run(dir: &Path, args: &[&str]) -> String {
    let out = vivianne_tools::proc::git_std(true)
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-gc-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    run(&dir, &["init", "-q", "-b", "main"]);
    run(&dir, &["config", "user.email", "t@t"]);
    run(&dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    std::fs::write(dir.join(".gitignore"), "ignored.log\n").unwrap();
    run(&dir, &["add", "."]);
    run(&dir, &["commit", "-q", "-m", "init"]);
    dir
}

#[test]
fn pathspecs_are_batched_under_the_command_line_limit() {
    let paths: Vec<String> = (0..2000)
        .map(|i| format!("src/some/long/path/segment/file-number-{i:05}.rs"))
        .collect();
    let groups = batch_paths(&paths);
    assert!(groups.len() > 1);
    assert!(
        groups
            .iter()
            .all(|g| g.iter().map(|p| p.len() + 1).sum::<usize>() <= MAX_PATHSPEC_CHARS)
    );
    assert_eq!(groups.concat(), paths);
    assert!(batch_paths(&[]).is_empty());
}

#[tokio::test]
async fn a_checkpoint_leaves_the_users_branch_index_and_files_alone() {
    let dir = repo("untouched");
    std::fs::write(dir.join("a.txt"), "two\n").unwrap();
    std::fs::write(dir.join("new.txt"), "fresh\n").unwrap();
    std::fs::write(dir.join("ignored.log"), "x").unwrap();
    run(&dir, &["add", "a.txt"]);
    let head = run(&dir, &["rev-parse", "HEAD"]);
    let status = run(&dir, &["status", "--porcelain"]);
    let snap = capture(&dir, "thread 1").await.unwrap();
    assert_eq!(snap.ordinal, 1);
    assert_eq!(run(&dir, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        run(&dir, &["status", "--porcelain"]),
        status,
        "index and files untouched"
    );
    assert_eq!(
        run(&dir, &["branch", "--list"]).trim_start_matches("* "),
        "main"
    );
    assert_eq!(
        run(&dir, &["show", &format!("{}:new.txt", snap.commit)]),
        "fresh"
    );
    assert!(
        run(&dir, &["ls-tree", "-r", "--name-only", &snap.commit])
            .lines()
            .all(|f| f != "ignored.log")
    );
    assert!(run(&dir, &["for-each-ref", NS]).contains("refs/viv/checkpoints/thread-1/ordinal/1"));
    assert_eq!(
        std::fs::read_dir(dir.join(".git"))
            .unwrap()
            .filter(|e| e
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("viv-index"))
            .count(),
        0
    );
}

#[tokio::test]
async fn ordinals_count_up_per_scope_and_old_ones_can_be_pruned() {
    let dir = repo("ordinals");
    for _ in 0..3 {
        capture(&dir, "a").await.unwrap();
    }
    capture(&dir, "b").await.unwrap();
    assert_eq!(
        list(&dir, "a")
            .await
            .unwrap()
            .iter()
            .map(|s| s.ordinal)
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert_eq!(list(&dir, "b").await.unwrap().len(), 1);
    assert_eq!(prune(&dir, "a", 1).await.unwrap(), 2);
    assert_eq!(
        list(&dir, "a")
            .await
            .unwrap()
            .iter()
            .map(|s| s.ordinal)
            .collect::<Vec<_>>(),
        [3]
    );
    assert_eq!(capture(&dir, "a").await.unwrap().ordinal, 4);
}

#[tokio::test]
async fn a_turns_diff_and_file_list_come_from_git_between_checkpoints() {
    let dir = repo("diff");
    let first = capture(&dir, "t").await.unwrap();
    std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(dir.join("made-by-shell.txt"), "hi\n").unwrap();
    let second = capture(&dir, "t").await.unwrap();
    let files = changed_files(&dir, &first.commit, &second.commit)
        .await
        .unwrap();
    assert_eq!(
        files,
        [
            ("a.txt".to_string(), 'M'),
            ("made-by-shell.txt".to_string(), 'A')
        ]
    );
    let (text, cut) = diff(&dir, &first.commit, &second.commit).await.unwrap();
    assert!(
        !cut && text.contains("+two") && text.contains("+hi"),
        "{text}"
    );
    assert_eq!(summary(&dir, "t").await.unwrap()[&2], 2);
}

#[tokio::test]
async fn the_last_run_is_what_changed_between_the_newest_two_checkpoints() {
    let dir = repo("lastrun");
    assert_eq!(last_run(&dir, "t").await.unwrap(), None);
    capture(&dir, "t").await.unwrap();
    assert_eq!(
        last_run(&dir, "t").await.unwrap(),
        None,
        "one checkpoint is a baseline, not a run"
    );
    std::fs::write(dir.join("a.txt"), "two\n").unwrap();
    capture(&dir, "t").await.unwrap();
    let run = last_run(&dir, "t").await.unwrap().unwrap();
    assert_eq!(
        (run.before, run.files),
        (1, vec![("a.txt".to_string(), 'M')])
    );
}

#[tokio::test]
async fn rollback_restores_changes_removes_new_files_and_can_be_undone() {
    let dir = repo("rollback");
    let first = capture(&dir, "t").await.unwrap();
    std::fs::write(dir.join("a.txt"), "changed\n").unwrap();
    std::fs::write(dir.join("extra.txt"), "x\n").unwrap();
    std::fs::write(dir.join("ignored.log"), "keep me").unwrap();
    capture(&dir, "t").await.unwrap();
    let head = run(&dir, &["rev-parse", "HEAD"]);
    let report = rollback(&dir, "t", first.ordinal).await.unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "one\n");
    assert!(!dir.join("extra.txt").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("ignored.log")).unwrap(),
        "keep me"
    );
    assert_eq!(
        run(&dir, &["rev-parse", "HEAD"]),
        head,
        "the branch didn't move"
    );
    assert_eq!(
        (report.restored, report.removed),
        (vec!["a.txt".to_string()], vec!["extra.txt".to_string()])
    );
    // The safety checkpoint holds what was there, so the rollback can be undone.
    rollback(&dir, "t", report.safety.unwrap().ordinal)
        .await
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("a.txt")).unwrap(),
        "changed\n"
    );
    assert!(dir.join("extra.txt").exists());
}

#[tokio::test]
async fn one_rollback_at_a_time_per_folder_and_unknown_checkpoints_are_refused() {
    let dir = repo("lease");
    capture(&dir, "t").await.unwrap();
    let held = Lease::take(&dir).unwrap();
    assert!(
        rollback(&dir, "t", 1)
            .await
            .unwrap_err()
            .contains("already running")
    );
    drop(held);
    assert!(
        rollback(&dir, "t", 99)
            .await
            .unwrap_err()
            .contains("No checkpoint 99")
    );
}

#[tokio::test]
async fn a_repository_with_no_commits_yet_can_still_be_checkpointed() {
    let dir = std::env::temp_dir().join(format!("viv-gc-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    run(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("f.txt"), "x").unwrap();
    let snap = capture(&dir, "t").await.unwrap();
    assert_eq!(run(&dir, &["show", &format!("{}:f.txt", snap.commit)]), "x");
    let plain = std::env::temp_dir().join(format!("viv-gc-plain-{}", std::process::id()));
    std::fs::create_dir_all(&plain).unwrap();
    assert!(
        capture(&plain, "t")
            .await
            .unwrap_err()
            .contains("isn't a git repository")
    );
}
