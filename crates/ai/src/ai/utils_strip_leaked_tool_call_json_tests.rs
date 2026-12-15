//! Tests for `utils.rs`.

use super::strip_leaked_tool_call_json;

#[test]
fn strips_a_leaked_tool_call_after_prose() {
    let text = r#"We'll call task twice.{"type":"toolCall","id":"chatcmpl-tool-9d4ad8db8449fc0d","name":"task","arguments":{"description":"x","prompt":"y"}}"#;
    assert_eq!(strip_leaked_tool_call_json(text), "We'll call task twice.");
}

#[test]
fn strips_a_leaked_tool_call_with_nested_objects_and_braces_in_strings() {
    let text = r#"Sure.{"type":"toolCall","id":"1","name":"task","arguments":{"note":"a { weird } string","nested":{"a":1}}} Done."#;
    assert_eq!(strip_leaked_tool_call_json(text), "Sure. Done.");
}

#[test]
fn leaves_ordinary_text_untouched() {
    let text = "This is a completely normal answer with no tool call JSON in it.";
    assert_eq!(strip_leaked_tool_call_json(text), text);
}

#[test]
fn leaves_unrelated_json_untouched() {
    let text = r#"Here's an example config: {"type":"config","enabled":true}"#;
    assert_eq!(strip_leaked_tool_call_json(text), text);
}

#[test]
fn handles_spaced_colon_variant() {
    let text = r#"Calling it now. {"type": "toolCall", "id": "1", "name": "task"}"#;
    assert_eq!(strip_leaked_tool_call_json(text), "Calling it now.");
}
