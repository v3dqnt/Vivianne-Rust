//! Actions runs, from JSON shaped as GitHub gives it.

use serde_json::json;

use super::*;

#[test]
fn what_can_be_done_with_a_run_follows_how_it_ended() {
    assert_eq!(
        run(&json!({ "status": "in_progress" }), 0).moves,
        [Move::Cancel]
    );
    assert_eq!(
        run(
            &json!({ "status": "completed", "conclusion": "failure" }),
            0
        )
        .moves,
        [Move::RerunFailed, Move::Rerun]
    );
    let done = run(
        &json!({ "status": "completed", "conclusion": "success", "name": "CI", "head_sha": "abcdef0123" }),
        0,
    );
    assert_eq!(done.moves, [Move::Rerun]);
    assert_eq!(
        (done.title.as_str(), done.commit.as_str()),
        ("CI", "abcdef0")
    );
}

#[test]
fn the_first_failed_job_is_the_one_to_open() {
    let jobs = json!({ "jobs": [
        { "id": 1, "conclusion": "success" },
        { "id": 2, "conclusion": "failure", "steps": [{ "name": "test" }] },
    ] });
    let found = detail(&json!({ "id": 9 }), Ok(jobs), 0);
    assert_eq!(found.failed_job, Some(2));
    assert_eq!(found.jobs[1].steps[0].name, "test");
    assert_eq!(
        detail(&json!({}), Err("no".to_owned()), 0)
            .problem
            .as_deref(),
        Some("no")
    );
}

#[test]
fn only_a_repository_goes_into_a_path() {
    assert_eq!(
        path_in(None, "runs/1").as_deref(),
        Ok("/repos/{repo}/actions/runs/1")
    );
    assert_eq!(
        path_in(Some("o/r"), "runs/1").as_deref(),
        Ok("/repos/o/r/actions/runs/1")
    );
    assert!(path_in(Some("o/r?x=1"), "runs/1").is_err());
    assert!(path_in(Some("../.."), "runs/1").is_err());
}

#[test]
fn a_log_says_when_it_is_only_the_end() {
    assert_eq!(
        log("one\ntwo"),
        Log {
            text: "one\ntwo".to_owned(),
            lines: 2,
            cut: false
        }
    );
    let long: String = (0..=super::super::logs::LOG_LINES)
        .map(|n| format!("{n}\n"))
        .collect();
    assert!(log(&long).cut);
}
