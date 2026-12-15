//! Tests for `simple.rs`.

use super::*;
use crate::builtin::Tool;

fn shell() -> Shell {
    Shell::new(Workspace::new(&std::env::temp_dir()))
}

#[tokio::test]
async fn runs_a_command_and_reports_exit_code() {
    let out = shell().execute(&json!({"command": "echo hello"}), "").await;
    assert!(!out.is_error);
    assert!(out.content.starts_with("exit 0"), "{}", out.content);
    assert!(out.content.contains("hello"), "{}", out.content);
    assert_eq!(out.details.unwrap()["exit_code"], 0);
}

#[tokio::test]
async fn missing_command_is_an_error_result() {
    assert!(shell().execute(&json!({}), "").await.is_error);
}

#[test]
fn long_output_keeps_the_tail() {
    let text = format!("{}END", "x".repeat(MAX_OUTPUT_BYTES * 2));
    let cut = truncate(text);
    assert!(cut.ends_with("END"));
    assert!(cut.len() < MAX_OUTPUT_BYTES + 100);
}
