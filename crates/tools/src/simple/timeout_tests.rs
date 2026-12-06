//! The shell tool's timeout when a call gives none: the default the settings set, kept under the maximum.

use serde_json::json;

use super::requested_secs;

#[test]
fn a_call_without_a_timeout_takes_the_default_it_was_given() {
    assert_eq!(requested_secs(&json!({"command": "ls"}), 300), 300);
}

#[test]
fn a_call_with_a_timeout_keeps_its_own() {
    assert_eq!(
        requested_secs(&json!({"command": "ls", "timeout_secs": 45}), 300),
        45
    );
}

#[test]
fn the_maximum_still_holds_for_a_saved_default() {
    assert_eq!(requested_secs(&json!({"command": "ls"}), 10_000), 600);
}
