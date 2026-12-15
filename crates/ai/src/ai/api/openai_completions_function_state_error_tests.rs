//! Tests for `openai_completions.rs`.

use super::parse_function_state_error;

#[test]
fn parses_the_degraded_function_shape_from_the_bug_report() {
    let body = r#"{"status":400,"title":"Bad Request","detail":"Function id '87ea0ddc-cff1-4bca-bf8b-3bd98a35ddd0': DEGRADED function cannot be invoked"}"#;
    assert_eq!(
        parse_function_state_error(body).as_deref(),
        Some("Function id '87ea0ddc-cff1-4bca-bf8b-3bd98a35ddd0': DEGRADED function cannot be invoked")
    );
}

#[test]
fn parses_the_original_function_not_found_404_shape() {
    let body = r#"{"status":404,"title":"Not Found","detail":"Function '23d4f03a-b8a6-4adb-a183-7daa083a09cc': Not found for account 'zAsFL7ClG2WADppS1pVwPdt_H5s96HFGhrDKAS8pMnQ'"}"#;
    assert!(parse_function_state_error(body).unwrap().contains("Not found for account"));
}

#[test]
fn returns_none_for_the_standard_openai_error_shape() {
    let body = r#"{"error":{"message":"Invalid API key","code":401}}"#;
    assert_eq!(parse_function_state_error(body), None);
}

#[test]
fn returns_none_when_detail_does_not_mention_a_function() {
    let body = r#"{"status":400,"title":"Bad Request","detail":"The model parameter is required"}"#;
    assert_eq!(parse_function_state_error(body), None);
}

#[test]
fn returns_none_for_malformed_body() {
    assert_eq!(parse_function_state_error("not json at all"), None);
    assert_eq!(parse_function_state_error(""), None);
}
