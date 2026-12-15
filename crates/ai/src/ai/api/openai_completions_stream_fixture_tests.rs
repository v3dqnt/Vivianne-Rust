//! Tests for `openai_completions.rs`.

use super::*;

/// Feed `data:` payloads (the JSON after each `data: `) through the
/// same state machine the live stream uses.
fn run(chunks: &[&str]) -> (AssistantMessage, Vec<StreamTokenEvent>) {
    let mut state = StreamState::default();
    let mut output = make_error_message("m", "nebius", "openai-chat", "");
    output.stop_reason = String::new();
    output.error_message = None;
    let mut events = Vec::new();
    for c in chunks {
        let chunk: ChatCompletionChunk = serde_json::from_str(c).unwrap_or_else(|e| panic!("bad fixture {c}: {e}"));
        events.extend(apply_chunk(&chunk, &mut state, &mut output, "s1"));
    }
    finalize_output(&mut output, &state);
    output.stop_reason = final_stop_reason(&state);
    (output, events)
}

fn text_of(m: &AssistantMessage) -> String {
    m.content.iter().filter_map(|c| if let MessageContent::Text { text } = c { Some(text.as_str()) } else { None }).collect()
}
fn thinking_of(m: &AssistantMessage) -> String {
    m.content.iter().filter_map(|c| if let MessageContent::Thinking { thinking, .. } = c { Some(thinking.as_str()) } else { None }).collect()
}
fn calls_of(m: &AssistantMessage) -> Vec<ToolCall> {
    m.content.iter().filter_map(|c| if let MessageContent::ToolCall(t) = c { Some(t.clone()) } else { None }).collect()
}

#[test]
fn reasoning_then_answer_keeps_them_apart() {
    let (m, events) = run(&[
        r#"{"choices":[{"index":0,"delta":{"role":"assistant","reasoning_content":"The user wants a greeting. "}}]}"#,
        r#"{"choices":[{"index":0,"delta":{"reasoning_content":"Keep it short."}}]}"#,
        r#"{"choices":[{"index":0,"delta":{"content":"Hello"}}]}"#,
        r#"{"choices":[{"index":0,"delta":{"content":" there!"},"finish_reason":"stop"}]}"#,
        r#"{"choices":[],"usage":{"prompt_tokens":12,"completion_tokens":9,"total_tokens":21}}"#,
    ]);
    assert_eq!(text_of(&m), "Hello there!");
    assert_eq!(thinking_of(&m), "The user wants a greeting. Keep it short.");
    assert_eq!(m.stop_reason, "stop");
    // The thinking was streamed as thinking, the answer as the answer.
    assert!(events.iter().filter(|e| e.is_thinking).count() == 2);
    assert!(events.iter().filter(|e| !e.is_thinking).count() == 2);
    // Usage arrives on a final chunk with no choices.
    assert_eq!(m.usage.input, 12);
    assert_eq!(m.usage.output, 9);
}

#[test]
fn the_reasoning_field_can_be_called_reasoning() {
    let (m, _) = run(&[
        r#"{"choices":[{"delta":{"reasoning":"hmm"}}]}"#,
        r#"{"choices":[{"delta":{"content":"Done."},"finish_reason":"stop"}]}"#,
    ]);
    assert_eq!(thinking_of(&m), "hmm");
    assert_eq!(text_of(&m), "Done.");
}

#[test]
fn tool_arguments_split_across_chunks_are_joined() {
    let (m, _) = run(&[
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_a","type":"function","function":{"name":"read","arguments":""}}]}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"{\"path\":"}}]}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"src/main.rs\"}"}}]}}]}"#,
        r#"{"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#,
    ]);
    let calls = calls_of(&m);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].id, "call_a");
    assert_eq!(calls[0].name, "read");
    assert_eq!(calls[0].arguments, serde_json::json!({ "path": "src/main.rs" }));
    assert_eq!(m.stop_reason, "tool_calls");
}

#[test]
fn two_tool_calls_in_one_turn_keep_their_own_arguments() {
    let (m, _) = run(&[
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c0","function":{"name":"read","arguments":"{\"path\":\"a\"}"}},{"index":1,"id":"c1","function":{"name":"grep","arguments":"{\"pattern\":"}}]}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":1,"function":{"arguments":"\"todo\"}"}}]},"finish_reason":"tool_calls"}]}"#,
    ]);
    let calls = calls_of(&m);
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].arguments, serde_json::json!({ "path": "a" }));
    assert_eq!(calls[1].arguments, serde_json::json!({ "pattern": "todo" }));
}

#[test]
fn a_reasoning_model_that_only_calls_a_tool_does_not_answer_with_its_thoughts() {
    // Reasoning first, then a tool call and no content: the chain of
    // thought must not become the visible reply.
    let (m, _) = run(&[
        r#"{"choices":[{"delta":{"reasoning_content":"I should read the file first."}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c","function":{"name":"read","arguments":"{\"path\":\"x\"}"}}]},"finish_reason":"tool_calls"}]}"#,
    ]);
    assert_eq!(text_of(&m), "", "no answer text: the model only called a tool");
    assert_eq!(thinking_of(&m), "I should read the file first.");
    assert_eq!(calls_of(&m).len(), 1);
}

#[test]
fn a_pure_reasoning_reply_is_still_shown() {
    // A model that streams its whole answer in the reasoning field and
    // calls nothing: better shown than blank.
    let (m, _) = run(&[
        r#"{"choices":[{"delta":{"reasoning_content":"The capital is Paris."},"finish_reason":"stop"}]}"#,
    ]);
    assert_eq!(text_of(&m), "The capital is Paris.");
}

#[test]
fn a_tool_call_without_an_id_gets_one() {
    let (m, _) = run(&[
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"bash","arguments":"{\"command\":\"ls\"}"}}]},"finish_reason":"stop"}]}"#,
    ]);
    let calls = calls_of(&m);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].id, "call_0");
    // A server that says "stop" while calling tools still gets the loop to run them.
    assert_eq!(m.stop_reason, "tool_calls");
}

#[test]
fn think_tags_in_content_are_split_out() {
    let (m, _) = run(&[
        r#"{"choices":[{"delta":{"content":"<think>plan it</think>The answer."},"finish_reason":"stop"}]}"#,
    ]);
    assert_eq!(thinking_of(&m), "plan it");
    assert_eq!(text_of(&m), "The answer.");
}

#[test]
fn length_is_reported_as_length() {
    let (m, _) = run(&[r#"{"choices":[{"delta":{"content":"cut off"},"finish_reason":"length"}]}"#]);
    assert_eq!(m.stop_reason, "length");
    assert_eq!(text_of(&m), "cut off");
}
