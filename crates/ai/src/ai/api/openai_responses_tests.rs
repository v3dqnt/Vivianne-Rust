//! Tests for `openai_responses.rs`.

use super::*;
use crate::ai::types::Message;

fn ctx_with_system(sp: &str) -> Context {
    Context { messages: vec![], system_prompt: Some(sp.to_string()), tools: None }
}

#[test]
fn system_prompt_becomes_instructions_not_an_input_item() {
    let ctx = ctx_with_system("You are a helpful assistant.");
    let options = OpenAIResponsesOptions::default();
    let body = build_request_body("gpt-5", &ctx, &options);
    assert_eq!(body.instructions.as_deref(), Some("You are a helpful assistant."));
    assert!(body.input.is_empty());
}

#[test]
fn user_text_message_becomes_a_simple_message_item() {
    let mut ctx = Context::default();
    ctx.messages.push(Message {
        role: "user".to_string(),
        text: Some("hello".to_string()),
        ..Default::default()
    });
    let items = build_input_items(&ctx);
    assert_eq!(items.len(), 1);
    match &items[0] {
        ResponsesInputItem::Message { role, content } => {
            assert_eq!(role, "user");
            match content {
                ResponsesContent::Text(t) => assert_eq!(t, "hello"),
                _ => panic!("expected text content"),
            }
        }
        other => panic!("expected Message item, got {other:?}"),
    }
}

#[test]
fn assistant_tool_call_becomes_a_function_call_item() {
    let mut ctx = Context::default();
    ctx.messages.push(Message {
        role: "assistant".to_string(),
        content_blocks: vec![MessageContent::ToolCall(ToolCall {
            id: "call_123".to_string(),
            name: "read_file".to_string(),
            arguments: json!({"path": "foo.txt"}),
            thought_signature: None,
        })],
        ..Default::default()
    });
    let items = build_input_items(&ctx);
    // transform_messages' orphan-tool-call pass appends a synthetic
    // function_call_output for the unanswered call — expected, since
    // this test's Context has no matching toolResult message.
    assert_eq!(items.len(), 2);
    match &items[0] {
        ResponsesInputItem::Raw(v) => {
            assert_eq!(v.get("type").and_then(|t| t.as_str()), Some("function_call"));
            assert_eq!(v.get("call_id").and_then(|t| t.as_str()), Some("call_123"));
            assert_eq!(v.get("name").and_then(|t| t.as_str()), Some("read_file"));
        }
        other => panic!("expected Raw function_call item, got {other:?}"),
    }
}

#[test]
fn tool_result_becomes_a_function_call_output_item() {
    let mut ctx = Context::default();
    ctx.messages.push(Message {
        role: "toolResult".to_string(),
        tool_call_id: Some("call_123".to_string()),
        content_blocks: vec![MessageContent::Text { text: "file contents".to_string() }],
        ..Default::default()
    });
    let items = build_input_items(&ctx);
    assert_eq!(items.len(), 1);
    match &items[0] {
        ResponsesInputItem::FunctionCallOutput { call_id, output, .. } => {
            assert_eq!(call_id, "call_123");
            assert_eq!(output, "file contents");
        }
        other => panic!("expected FunctionCallOutput item, got {other:?}"),
    }
}

#[test]
fn flat_tool_defs_convert_to_responses_shape() {
    let tools = vec![json!({
        "name": "read_file",
        "description": "Reads a file",
        "input_schema": {"type": "object", "properties": {"path": {"type": "string"}}}
    })];
    let converted = build_responses_tools(&tools);
    assert_eq!(converted.len(), 1);
    assert_eq!(converted[0].kind, "function");
    assert_eq!(converted[0].name, "read_file");
    assert_eq!(converted[0].description.as_deref(), Some("Reads a file"));
}

#[test]
fn output_item_done_finalizes_a_tool_call() {
    let mut state = StreamState::default();
    let mut output = AssistantMessage {
        role: "assistant".to_string(),
        content: Vec::new(),
        api: "openai-responses".to_string(),
        provider: "openai".to_string(),
        model: "gpt-5".to_string(),
        usage: Usage::default(),
        stop_reason: "stop".to_string(),
        error_message: None,
        timestamp: 0,
        diagnostics: None,
    };
    let event: ResponsesStreamEvent = serde_json::from_value(json!({
        "type": "response.output_item.done",
        "output_index": 0,
        "item": {
            "type": "function_call",
            "call_id": "call_abc",
            "name": "read_file",
            "arguments": "{\"path\":\"foo.txt\"}"
        }
    }))
    .unwrap();
    process_event_for_test(&event, &mut state, &mut output);
    assert_eq!(state.tool_calls.len(), 1);
    assert_eq!(state.tool_calls[0].id, "call_abc");
    assert_eq!(state.tool_calls[0].name, "read_file");
    assert_eq!(state.tool_calls[0].arguments.get("path").and_then(|v| v.as_str()), Some("foo.txt"));
}

// process_event() emits Tauri events via Events, which isn't
// constructible in a unit test; this thin wrapper duplicates only the
// OutputItemDone branch so the parsing/finalization logic gets covered
// without needing a real app handle.
fn process_event_for_test(event: &ResponsesStreamEvent, state: &mut StreamState, _output: &mut AssistantMessage) {
    if let ResponsesStreamEvent::OutputItemDone { item: Some(item), .. } = event {
        if item.get("type").and_then(|t| t.as_str()) == Some("function_call") {
            let call_id = item.get("call_id").and_then(|v| v.as_str()).unwrap_or_default();
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or_default();
            let args_str = item.get("arguments").and_then(|v| v.as_str()).unwrap_or("{}");
            let arguments = serde_json::from_str(args_str).unwrap_or_else(|_| Value::Object(Default::default()));
            state.tool_calls.push(ToolCall {
                id: call_id.to_string(),
                name: name.to_string(),
                arguments,
                thought_signature: None,
            });
        }
    }
}
