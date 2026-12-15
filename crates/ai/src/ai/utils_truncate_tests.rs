//! Tests for `utils.rs`.

use super::truncate_error_text;

#[test]
fn short_text_is_left_alone() {
    assert_eq!(truncate_error_text("abc", 3), "abc");
}

#[test]
fn long_text_is_cut_on_a_character_boundary() {
    // Each "é" is two bytes: a byte cut at 3 would split one in half.
    assert_eq!(truncate_error_text("ééééé", 3), "ééé... [truncated 2 chars]");
}
