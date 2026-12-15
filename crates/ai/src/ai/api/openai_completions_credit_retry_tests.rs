//! Tests for `openai_completions.rs`.

use super::parse_openrouter_affordable_tokens;

#[test]
fn parses_the_real_openrouter_error_shape() {
    let body = r#"{"error":{"message":"This request requires more credits, or fewer max_tokens. You requested up to 4096 tokens, but can only afford 38. To increase, visit https://openrouter.ai/settings/credits and upgrade to a paid account","code":402}}"#;
    assert_eq!(parse_openrouter_affordable_tokens(body), Some(38));
}

#[test]
fn returns_none_for_unrelated_errors() {
    let body = r#"{"error":{"message":"Invalid API key","code":401}}"#;
    assert_eq!(parse_openrouter_affordable_tokens(body), None);
}

#[test]
fn returns_none_for_malformed_body() {
    assert_eq!(parse_openrouter_affordable_tokens("not json at all"), None);
    assert_eq!(parse_openrouter_affordable_tokens(""), None);
}
