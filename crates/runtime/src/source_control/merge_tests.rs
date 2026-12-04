//! The GitHub switch of a project stops merges and auto-merges before anything is asked of GitHub. The rule is a pure
//! function, so these tests never read the settings file or call the network.

use super::*;

#[test]
fn with_github_off_a_merge_and_an_auto_merge_are_refused() {
    let why = allow_github(false).expect_err("refused");
    assert!(why.contains("GitHub is turned off"), "{why}");
}

#[test]
fn with_github_on_a_merge_may_be_asked_for() {
    assert!(allow_github(true).is_ok());
}
