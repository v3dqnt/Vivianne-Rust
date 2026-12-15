//! Part of `anthropic.rs`.

use super::*;

pub(super) fn process_event(
    app: &Events,
    stream_id: &str,
    parsed: &Value,
    output: &mut AssistantMessage,
    blocks: &mut Vec<Block>,
    saw_message_start: &mut bool,
    saw_message_stop: &mut bool,
) -> Result<(), String> {
    let event_type = parsed["type"].as_str().unwrap_or("");

    match event_type {
        "message_start" => {
            *saw_message_start = true;
            let usage = &parsed["message"]["usage"];
            output.usage.input = usage["input_tokens"].as_u64().unwrap_or(0) as u32;
            output.usage.output = usage["output_tokens"].as_u64().unwrap_or(0) as u32;
            output.usage.cache_read = usage["cache_read_input_tokens"].as_u64().unwrap_or(0) as u32;
            output.usage.cache_write = usage["cache_creation_input_tokens"].as_u64().unwrap_or(0) as u32;
            output.usage.total_tokens = output.usage.input + output.usage.output + output.usage.cache_read + output.usage.cache_write;
        }

        "message_delta" => {
            if let Some(reason) = parsed["delta"]["stop_reason"].as_str() {
                let mapped = map_stop_reason(reason);
                output.stop_reason = mapped.to_string();
                if mapped == "error" {
                    if let Some(explanation) = parsed["delta"]["stop_details"]["explanation"].as_str() {
                        output.error_message = Some(explanation.to_string());
                    }
                }
            }
            let usage = &parsed["usage"];
            if let Some(v) = usage["input_tokens"].as_u64() {
                output.usage.input = v as u32;
            }
            if let Some(v) = usage["output_tokens"].as_u64() {
                output.usage.output = v as u32;
            }
            if let Some(v) = usage["cache_read_input_tokens"].as_u64() {
                output.usage.cache_read = v as u32;
            }
            if let Some(v) = usage["cache_creation_input_tokens"].as_u64() {
                output.usage.cache_write = v as u32;
            }
            output.usage.total_tokens = output.usage.input + output.usage.output + output.usage.cache_read + output.usage.cache_write;
        }

        "message_stop" => {
            *saw_message_stop = true;
        }

        "content_block_start" => {
            let api_index = parsed["index"].as_u64().unwrap_or(0) as usize;
            let block_type = parsed["content_block"]["type"].as_str().unwrap_or("");

            match block_type {
                "text" => {
                    let content_index = output.content.len();
                    output.content.push(MessageContent::Text { text: String::new() });
                    blocks.push(Block::Text { text: String::new(), index: api_index, content_index });

                    let _ = app.emit(
                        "ai-stream-token",
                        StreamTokenEvent { stream_id: stream_id.to_string(), delta: String::new(), done: false, message: None, is_thinking: false },
                    );
                }
                "thinking" => {
                    let content_index = output.content.len();
                    output.content.push(MessageContent::Thinking {
                        thinking: String::new(),
                        thinking_signature: None,
                        redacted: false,
                    });
                    blocks.push(Block::Thinking {
                        thinking: String::new(),
                        thinking_signature: String::new(),
                        index: api_index,
                        content_index,
                    });
                }
                "redacted_thinking" => {
                    let data = parsed["content_block"]["data"].as_str().unwrap_or("").to_string();
                    output.content.push(MessageContent::Thinking {
                        thinking: "[Reasoning redacted]".to_string(),
                        thinking_signature: Some(data),
                        redacted: true,
                    });
                }
                "tool_use" => {
                    let id = parsed["content_block"]["id"].as_str().unwrap_or("").to_string();
                    let name = parsed["content_block"]["name"].as_str().unwrap_or("").to_string();
                    let content_index = output.content.len();
                    output.content.push(MessageContent::ToolCall(ToolCall {
                        id: id.clone(),
                        name: name.clone(),
                        arguments: json!({}),
                        thought_signature: None,
                    }));
                    blocks.push(Block::ToolCall {
                        id,
                        name,
                        partial_json: String::new(),
                        index: api_index,
                        content_index,
                    });
                }
                _ => {}
            }
        }

        "content_block_delta" => {
            let api_index = parsed["index"].as_u64().unwrap_or(0) as usize;
            let delta_type = parsed["delta"]["type"].as_str().unwrap_or("");

            match delta_type {
                "text_delta" => {
                    let text = parsed["delta"]["text"].as_str().unwrap_or("");
                    if let Some(Block::Text { text: t, content_index, .. }) = blocks.iter_mut().find(|b| b.api_index() == api_index) {
                        t.push_str(text);
                        let ci = *content_index;
                        if let Some(MessageContent::Text { text: ct }) = output.content.get_mut(ci) {
                            *ct = t.clone();
                        }
                    }
                    let _ = app.emit(
                        "ai-stream-token",
                        StreamTokenEvent {
                            stream_id: stream_id.to_string(),
                            delta: text.to_string(),
                            done: false,
                            message: None,
                            is_thinking: false,
                        },
                    );
                }

                "thinking_delta" => {
                    let thinking_text = parsed["delta"]["thinking"].as_str().unwrap_or("");
                    if let Some(Block::Thinking { thinking: t, content_index, .. }) = blocks.iter_mut().find(|b| b.api_index() == api_index) {
                        t.push_str(thinking_text);
                        let ci = *content_index;
                        if let Some(MessageContent::Thinking { thinking: ct, .. }) = output.content.get_mut(ci) {
                            *ct = t.clone();
                        }
                    }
                    let _ = app.emit(
                        "ai-stream-token",
                        StreamTokenEvent {
                            stream_id: stream_id.to_string(),
                            delta: thinking_text.to_string(),
                            done: false,
                            message: None,
                            is_thinking: true,
                        },
                    );
                }

                "input_json_delta" => {
                    let partial = parsed["delta"]["partial_json"].as_str().unwrap_or("");
                    if let Some(Block::ToolCall { partial_json, content_index, .. }) = blocks.iter_mut().find(|b| b.api_index() == api_index) {
                        partial_json.push_str(partial);
                        let pj = partial_json.clone();
                        let ci = *content_index;
                        // Parse best-effort
                        if let Ok(args) = serde_json::from_str::<Value>(&pj) {
                            if let Some(MessageContent::ToolCall(tc)) = output.content.get_mut(ci) {
                                tc.arguments = args;
                            }
                        }
                    }
                    let _ = app.emit(
                        "ai-stream-token",
                        StreamTokenEvent {
                            stream_id: stream_id.to_string(),
                            delta: partial.to_string(),
                            done: false,
                            message: None,
                            is_thinking: false,
                        },
                    );
                }

                "signature_delta" => {
                    let sig = parsed["delta"]["signature"].as_str().unwrap_or("");
                    if let Some(Block::Thinking { thinking_signature, content_index, .. }) = blocks.iter_mut().find(|b| b.api_index() == api_index) {
                        thinking_signature.push_str(sig);
                        let ts = thinking_signature.clone();
                        let ci = *content_index;
                        if let Some(MessageContent::Thinking { thinking_signature: tss, .. }) = output.content.get_mut(ci) {
                            *tss = if ts.is_empty() { None } else { Some(ts) };
                        }
                    }
                }

                _ => {}
            }
        }

        "content_block_stop" => {
            let api_index = parsed["index"].as_u64().unwrap_or(0) as usize;
            if let Some(pos) = blocks.iter().position(|b| b.api_index() == api_index) {
                let block = blocks.remove(pos);
                if let Block::ToolCall { partial_json, content_index, .. } = block {
                    // Finalize tool call arguments
                    if let Ok(args) = serde_json::from_str::<Value>(&partial_json) {
                        if let Some(MessageContent::ToolCall(tc)) = output.content.get_mut(content_index) {
                            tc.arguments = args;
                        }
                    }
                    // Override stop reason to toolUse if any tool call present
                    output.stop_reason = "toolUse".to_string();
                }
            }
        }

        _ => {}
    }

    Ok(())
}
