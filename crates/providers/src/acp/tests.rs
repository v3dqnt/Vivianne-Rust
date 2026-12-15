//! Tests for `mod.rs`.

use super::*;

#[test]
fn setup_output_is_cut_to_its_last_lines_without_npm_warnings() {
    let text = "npm warn deprecated x\nline 1\nline 2\nline 3";
    assert_eq!(last_lines(text, 2), "line 2\nline 3");
    assert_eq!(last_lines("", 3), "");
}

#[test]
fn only_a_download_failure_counts_as_a_failed_setup() {
    assert!(fetch_failed("npm ERR! code E404"));
    assert!(!fetch_failed("agent: nothing to read"));
}

#[test]
fn resetting_with_nothing_running_drops_nothing() {
    assert_eq!(Acp::new().reset(), 0);
    assert!(Acp::new().session_info("t", "a").is_none());
}

#[test]
fn the_providers_own_name_is_harness() {
    assert_eq!(PROVIDER, "harness");
}
