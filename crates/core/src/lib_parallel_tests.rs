//! Tests for `lib.rs`.

use super::*;

#[test]
fn only_tools_that_read_and_keep_no_state_may_overlap() {
    for name in ["read", "grep", "glob", "ls", "read_thread"] {
        assert!(is_parallel_safe(name), "{name}");
    }
    for name in [
        "write",
        "edit",
        "shell",
        "debug",
        "task",
        "lsp",
        "present",
        "mcp__x__y",
        "unknown",
    ] {
        assert!(!is_parallel_safe(name), "{name}");
    }
    // Whatever may overlap also only looks: a call that needs approval is never one of them.
    assert!(PARALLEL_SAFE_TOOLS.iter().all(|name| is_look_only(name)));
}
