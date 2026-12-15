//! Tests for `ledger.rs`.

use super::*;

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-ledger-{}", uuid::Uuid::new_v4()));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[test]
fn two_different_keys_never_share_a_file_and_none_climbs_out() {
    assert_eq!(file_stem("a1-b_2"), "a1-b_2");
    assert_ne!(file_stem("a/b"), file_stem("a-b"));
    assert!(!file_stem("../../etc/passwd").contains(['/', '\\', '.']));
}

#[test]
fn a_task_counts_what_it_spends_and_is_stopped_by_its_caps() {
    let root = scratch();
    let mut l = begin_in(&root, "t1", "fix the parser", Some("/w"), Some(1.0), None);
    assert_eq!(l.cap_reached(now_ms()), None);
    update_in(&root, "t1", |l| {
        l.spent_usd += 1.5;
        l.steps += 3;
    });
    l = read(&path_in(&root, "t1")).expect("saved");
    assert!(
        l.cap_reached(now_ms())
            .is_some_and(|why| why.contains("$1.00"))
    );
    let mut raised = l.clone();
    raised.extend(Some(2.0), None);
    assert_eq!(
        raised.cap_usd,
        Some(3.5),
        "a cap already passed grows from what was spent"
    );
    let timed = Ledger {
        cap_usd: None,
        deadline_ms: Some(5),
        ..l
    };
    assert!(timed.cap_reached(6).is_some_and(|why| why.contains("time")));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_pause_the_user_asked_for_beats_a_run_that_ended_fine() {
    let root = scratch();
    begin_in(&root, "t-pause", "x", None, None, None);
    request_pause("t-pause");
    assert!(take_pause_request("t-pause"));
    assert!(!take_pause_request("t-pause"), "a request is taken once");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn only_work_that_was_cut_off_in_this_project_and_can_be_carried_on_is_offered() {
    let root = scratch();
    begin_in(&root, "running", "a", Some("/w"), None, None);
    begin_in(&root, "elsewhere", "b", Some("/other"), None, None);
    begin_in(&root, "no-thread", "c", Some("/w"), None, None);
    begin_in(&root, "finished", "d", Some("/w"), None, None);
    update_in(&root, "finished", |l| l.set_status(Status::Done, None));
    let offered: Vec<String> = resumable_in(&root, "/w", now_ms(), |key| key != "no-thread")
        .into_iter()
        .map(|l| l.key)
        .collect();
    assert_eq!(offered, ["running"]);
    assert!(
        resumable_in(&root, "/w", now_ms() + 8 * 24 * 3_600_000, |_| true).is_empty(),
        "a week old is let go"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn old_tasks_that_ended_are_cleaned_up_and_live_ones_stay() {
    let root = scratch();
    begin_in(&root, "done-old", "a", None, None, None);
    update_in(&root, "done-old", |l| l.set_status(Status::Done, None));
    begin_in(&root, "live", "b", None, None, None);
    prune_in(&root, now_ms() + 40 * 24 * 3_600_000, 30);
    assert!(read(&path_in(&root, "done-old")).is_none());
    assert!(read(&path_in(&root, "live")).is_some());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn completed_plan_items_become_milestones_once_and_the_briefing_says_what_is_left() {
    let mut l = begin_in(&scratch(), "t2", "ship it", None, Some(5.0), None);
    l.spent_usd = 0.4;
    let plan = vec![
        (
            "Write parser".to_owned(),
            "completed".to_owned(),
            Some("done".to_owned()),
        ),
        ("Add tests".to_owned(), "in_progress".to_owned(), None),
    ];
    assert_eq!(l.record_todos(&plan).len(), 1);
    assert!(
        l.record_todos(&plan).is_empty(),
        "a milestone is recorded once"
    );
    let brief = l.briefing();
    assert!(
        brief.contains("1. Write parser — done")
            && brief.contains("Add tests (in progress)")
            && brief.contains("of $5.00"),
        "{brief}"
    );
}

#[test]
fn the_old_apps_ledger_files_still_load() {
    let json = r#"{"key":"k","objective":"o","status":"waiting","startedAt":1,"updatedAt":2,"waitUntil":9,"milestones":[{"title":"t","at":3}],"goal":{"phase":"x"}}"#;
    let l: Ledger = serde_json::from_str(json).expect("loads");
    assert_eq!(
        (l.status, l.wait_until, l.milestones.len()),
        (Status::Waiting, Some(9), 1)
    );
}
