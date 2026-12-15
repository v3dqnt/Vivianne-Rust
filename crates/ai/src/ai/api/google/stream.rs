//! Part of `google.rs`.

use super::*;


// ── Streaming state ───────────────────────────────────────────────────────────

#[derive(Debug)]
pub(super) enum CurrentBlock {
    Text {
        text: String,
        text_signature: Option<String>,
        content_index: usize,
    },
    Thinking {
        thinking: String,
        thinking_signature: Option<String>,
        content_index: usize,
    },
}

pub(super) fn process_chunk(
    app: &Events,
    stream_id: &str,
    chunk: &Value,
    output: &mut AssistantMessage,
    current_block: &mut Option<CurrentBlock>,
) -> Result<(), String> {
    let candidate = match chunk["candidates"].as_array().and_then(|a| a.first()) {
        Some(c) => c,
        None => {
            // Check for usage metadata even on chunks without candidates
            update_usage(output, &chunk["usageMetadata"]);
            return Ok(());
        }
    };

    if let Some(parts) = candidate["content"]["parts"].as_array() {
        for part in parts {
            if let Some(text) = part.get("text").and_then(|v| v.as_str()) {
                let part_is_thinking = is_thinking_part(part);
                let thought_sig = part.get("thoughtSignature").and_then(|v| v.as_str());

                // Do we need to switch block type?
                let need_switch = match current_block {
                    None => true,
                    Some(CurrentBlock::Thinking { .. }) => !part_is_thinking,
                    Some(CurrentBlock::Text { .. }) => part_is_thinking,
                };

                if need_switch {
                    // Close current block first
                    close_current_block(app, stream_id, current_block, output);

                    // Open new block
                    if part_is_thinking {
                        let ci = output.content.len();
                        output.content.push(MessageContent::Thinking {
                            thinking: String::new(),
                            thinking_signature: None,
                            redacted: false,
                        });
                        *current_block = Some(CurrentBlock::Thinking {
                            thinking: String::new(),
                            thinking_signature: thought_sig.map(|s| s.to_string()),
                            content_index: ci,
                        });
                    } else {
                        let ci = output.content.len();
                        output.content.push(MessageContent::Text { text: String::new() });
                        *current_block = Some(CurrentBlock::Text {
                            text: String::new(),
                            text_signature: thought_sig.map(|s| s.to_string()),
                            content_index: ci,
                        });
                    }
                }

                // Append text to current block
                match current_block {
                    Some(CurrentBlock::Thinking { thinking, thinking_signature, content_index }) => {
                        thinking.push_str(text);
                        *thinking_signature = retain_thought_signature(thinking_signature.as_deref(), thought_sig);
                        let ci = *content_index;
                        if let Some(MessageContent::Thinking { thinking: ct, thinking_signature: cts, .. }) =
                            output.content.get_mut(ci)
                        {
                            *ct = thinking.clone();
                            *cts = thinking_signature.clone();
                        }
                        // Emit token event for thinking deltas
                        let _ = app.emit(
                            "ai-stream-token",
                            StreamTokenEvent {
                                stream_id: stream_id.to_string(),
                                delta: text.to_string(),
                                done: false,
                                message: None,
                                is_thinking: true,
                            },
                        );
                    }
                    Some(CurrentBlock::Text { text: t, text_signature, content_index }) => {
                        t.push_str(text);
                        *text_signature = retain_thought_signature(text_signature.as_deref(), thought_sig);
                        let ci = *content_index;
                        if let Some(MessageContent::Text { text: ct }) = output.content.get_mut(ci) {
                            *ct = t.clone();
                        }
                        // Emit token event for text deltas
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
                    None => {}
                }
            }

            // Function call part
            if let Some(fc) = part.get("functionCall") {
                // Close any open text/thinking block
                close_current_block(app, stream_id, current_block, output);

                let fc_name = fc.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let fc_args = fc.get("args").cloned().unwrap_or(json!({}));
                let provided_id = fc.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());
                let thought_sig = part.get("thoughtSignature").and_then(|v| v.as_str()).map(|s| s.to_string());

                // Generate unique ID if needed
                let already_used = provided_id.as_ref().map(|pid| {
                    output.content.iter().any(|b| {
                        if let MessageContent::ToolCall(tc) = b {
                            tc.id == *pid
                        } else {
                            false
                        }
                    })
                }).unwrap_or(false);

                let tool_call_id = match provided_id {
                    Some(id) if !already_used => id,
                    _ => next_tool_call_id(&fc_name),
                };

                let tool_call = ToolCall {
                    id: tool_call_id,
                    name: fc_name,
                    arguments: fc_args,
                    thought_signature: thought_sig,
                };

                output.content.push(MessageContent::ToolCall(tool_call));
            }
        }
    }

    // Finish reason
    if let Some(reason) = candidate["finishReason"].as_str() {
        output.stop_reason = map_stop_reason(reason).to_string();
        // If any tool calls, override to toolUse
        if output.content.iter().any(|b| matches!(b, MessageContent::ToolCall(_))) {
            output.stop_reason = "toolUse".to_string();
        }
    }

    // Usage metadata
    update_usage(output, &chunk["usageMetadata"]);

    Ok(())
}

pub(super) fn close_current_block(
    _app: &Events,
    _stream_id: &str,
    current_block: &mut Option<CurrentBlock>,
    _output: &mut AssistantMessage,
) {
    if current_block.is_none() {
        return;
    }
    // The block is already stored in output.content; just clear the tracking var
    *current_block = None;
}

pub(super) fn update_usage(output: &mut AssistantMessage, meta: &Value) {
    if meta.is_null() {
        return;
    }
    let prompt_tokens = meta["promptTokenCount"].as_u64().unwrap_or(0) as u32;
    let cached = meta["cachedContentTokenCount"].as_u64().unwrap_or(0) as u32;
    let candidates = meta["candidatesTokenCount"].as_u64().unwrap_or(0) as u32;
    let thoughts = meta["thoughtsTokenCount"].as_u64().unwrap_or(0) as u32;
    let total = meta["totalTokenCount"].as_u64().unwrap_or(0) as u32;

    output.usage.input = prompt_tokens.saturating_sub(cached);
    output.usage.output = candidates + thoughts;
    output.usage.cache_read = cached;
    output.usage.cache_write = 0;
    output.usage.total_tokens = total;
}
