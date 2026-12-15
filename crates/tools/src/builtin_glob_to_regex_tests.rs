//! Tests for `builtin.rs`.

use super::*;

#[test]
fn single_star_does_not_cross_a_path_separator() {
    let re = glob_to_regex("src/*.rs").unwrap();
    assert!(re.is_match("src/foo.rs"));
    assert!(!re.is_match("src/nested/foo.rs"), "a single * must not reach across a /");
}

#[test]
fn double_star_crosses_path_separators() {
    let re = glob_to_regex("**/*.ts").unwrap();
    assert!(re.is_match("foo.ts"));
    assert!(re.is_match("src/nested/deep/foo.ts"));
}

#[test]
fn question_mark_matches_one_non_separator_char() {
    let re = glob_to_regex("a?.txt").unwrap();
    assert!(re.is_match("ab.txt"));
    assert!(!re.is_match("a/.txt"), "? must not match a path separator");
}

#[test]
fn double_star_slash_also_matches_zero_directories() {
    // `**/*.ts` is the standard idiom for "at any depth, including the
    // root" — it must match a root-level file too, not just ones nested
    // under at least one directory.
    let re = glob_to_regex("**/*.ts").unwrap();
    assert!(re.is_match("foo.ts"));
}
