use serde_json::json;

use super::*;

/// What a recorded answer says as it streams, and the message it ends as.
fn play(events: &[Value]) -> (Vec<(String, bool)>, AssistantMessage) {
    let (app, mut heard) = Events::to_one();
    let mut output = AssistantMessage {
        role: "assistant".into(),
        content: vec![],
        api: String::new(),
        provider: String::new(),
        model: String::new(),
        usage: Usage::default(),
        stop_reason: "stop".into(),
        error_message: None,
        timestamp: 0,
        diagnostics: None,
    };
    let (mut blocks, mut started, mut stopped) = (Vec::new(), false, false);
    for event in events {
        process_event(&app, "s", event, &mut output, &mut blocks, &mut started, &mut stopped).unwrap();
    }
    for block in blocks {
        close_block(block, &mut output);
    }
    let mut said = Vec::new();
    while let Ok((_, token)) = heard.try_recv() {
        let delta = token["delta"].as_str().unwrap().to_owned();
        if !delta.is_empty() {
            said.push((delta, token["isThinking"].as_bool().or(token["is_thinking"].as_bool()).unwrap_or(false)));
        }
    }
    (said, output)
}

fn delta(index: u64, body: Value) -> Value {
    json!({ "type": "content_block_delta", "index": index, "delta": body })
}

#[test]
fn a_tool_calls_arguments_are_not_said_as_text_and_arrive_whole() {
    let (said, output) = play(&[
        json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text" } }),
        delta(0, json!({ "type": "text_delta", "text": "Looking " })),
        delta(0, json!({ "type": "text_delta", "text": "now." })),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "content_block_start", "index": 1, "content_block": { "type": "tool_use", "id": "t1", "name": "read" } }),
        delta(1, json!({ "type": "input_json_delta", "partial_json": "{\"path\":" })),
        delta(1, json!({ "type": "input_json_delta", "partial_json": "\"a.rs\"}" })),
        json!({ "type": "content_block_stop", "index": 1 }),
    ]);
    let words: Vec<&str> = said.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(words, ["Looking ", "now."]);
    assert!(matches!(&output.content[0], MessageContent::Text { text } if text == "Looking now."));
    assert!(matches!(&output.content[1], MessageContent::ToolCall(call) if call.arguments == json!({ "path": "a.rs" })));
    assert_eq!(output.stop_reason, "toolUse");
}

#[test]
fn a_block_that_never_closed_keeps_what_it_said() {
    let (_, output) = play(&[
        json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text" } }),
        delta(0, json!({ "type": "text_delta", "text": "half" })),
    ]);
    assert!(matches!(&output.content[0], MessageContent::Text { text } if text == "half"));
}
