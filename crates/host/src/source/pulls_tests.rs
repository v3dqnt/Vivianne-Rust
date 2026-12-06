//! Pull requests, from JSON shaped as GitHub gives it.

use serde_json::json;

use super::*;

#[test]
fn a_pull_requests_state_is_one_word() {
    assert_eq!(state_of(&json!({ "state": "open" })), State::Open);
    assert_eq!(
        state_of(&json!({ "state": "open", "draft": true })),
        State::Draft
    );
    assert_eq!(state_of(&json!({ "state": "closed" })), State::Closed);
    assert_eq!(
        state_of(&json!({ "state": "closed", "merged_at": "2026-01-01T00:00:00Z" })),
        State::Merged
    );
}

#[test]
fn a_changed_file_carries_a_whole_diff_when_github_gave_a_patch() {
    let text = file(
        &json!({ "filename": "src/a.rs", "status": "modified", "additions": 1, "deletions": 1, "patch": "@@ -1 +1 @@\n-two\n+TWO" }),
    );
    assert_eq!(
        text.diff.as_deref(),
        Some(
            "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1 @@\n-two\n+TWO\n"
        )
    );
    assert_eq!(file(&json!({ "filename": "a.png" })).diff, None);
}

#[test]
fn a_review_says_what_it_decided_and_a_part_that_failed_says_why() {
    let approved = review(
        &json!({ "id": 3, "state": "APPROVED", "user": { "login": "ana" } }),
        0,
    );
    assert_eq!(approved.who, "ana");
    assert!(approved.when.starts_with("approved"));
    let failed: Part<File> = part(Err("no".to_owned()), |_| Vec::new());
    assert_eq!(failed.problem.as_deref(), Some("no"));
}
