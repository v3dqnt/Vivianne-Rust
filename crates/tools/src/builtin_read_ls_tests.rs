//! Tests for `builtin.rs`.

use super::*;

#[test]
fn gitignore_matches_directory_pattern() {
    let mut set = IgnoreSet::default();
    set.rules.push(IgnoreRule {
        pattern: regex::Regex::new(&build_ignore_regex("build", false)).unwrap(),
        negate: false,
        dir_only: true,
    });
    assert!(set.is_ignored("build", true));
    assert!(!set.is_ignored("build.rs", false));
}

#[test]
fn parse_pages() {
    assert_eq!(parse_page_range("1-3", 10), vec![1, 2, 3]);
    assert_eq!(parse_page_range("2,4,6-7", 10), vec![2, 4, 6, 7]);
}
