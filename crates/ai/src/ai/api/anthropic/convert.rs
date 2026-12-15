//! Part of `anthropic.rs`.

use super::*;


// ── Map stop reason ───────────────────────────────────────────────────────────

pub(super) fn map_stop_reason(reason: &str) -> &'static str {
    match reason {
        "end_turn" | "stop_sequence" | "pause_turn" => "stop",
        "max_tokens" => "length",
        "tool_use" => "toolUse",
        "refusal" | "sensitive" => "error",
        _ => "stop",
    }
}

// ── Convert messages to Anthropic format ─────────────────────────────────────

pub(super) fn normalize_tool_call_id(id: &str) -> String {
    let normalized: String = id
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    normalized.chars().take(64).collect()
}

pub(super) fn convert_messages(context: &Context, provider: &str, model_id: &str) -> Vec<Value> {
    use crate::ai::api::transform_messages::{transform_messages, TransformOptions};

    let opts = TransformOptions {
        supports_images: true,
        target_provider: provider.to_string(),
        target_api: "anthropic-messages".to_string(),
        target_model_id: model_id.to_string(),
        normalize_tool_call_id: Some(Box::new(|id: &str| normalize_tool_call_id(id))),
    };

    let transformed = transform_messages(context.messages.clone(), &opts);
    let mut result: Vec<Value> = Vec::new();
    let mut i = 0;

    while i < transformed.len() {
        let msg = &transformed[i];
        match msg.role.as_str() {
            "user" => {
                if let Some(ref text) = msg.text {
                    if !text.trim().is_empty() {
                        result.push(json!({ "role": "user", "content": text }));
                    }
                } else if !msg.content_blocks.is_empty() {
                    let blocks: Vec<Value> = msg
                        .content_blocks
                        .iter()
                        .filter_map(|b| match b {
                            MessageContent::Text { text } => {
                                if text.trim().is_empty() {
                                    None
                                } else {
                                    Some(json!({ "type": "text", "text": text }))
                                }
                            }
                            MessageContent::Image { base64, media_type, .. } => {
                                Some(json!({
                                    "type": "image",
                                    "source": {
                                        "type": "base64",
                                        "media_type": media_type.as_deref().unwrap_or("image/jpeg"),
                                        "data": base64.as_deref().unwrap_or("")
                                    }
                                }))
                            }
                            _ => None,
                        })
                        .collect();
                    if !blocks.is_empty() {
                        result.push(json!({ "role": "user", "content": blocks }));
                    }
                }
                i += 1;
            }
            "assistant" => {
                let mut blocks: Vec<Value> = Vec::new();
                for b in &msg.content_blocks {
                    match b {
                        MessageContent::Text { text } => {
                            if !text.trim().is_empty() {
                                blocks.push(json!({ "type": "text", "text": text }));
                            }
                        }
                        MessageContent::Thinking { thinking, thinking_signature, redacted } => {
                            if *redacted {
                                if let Some(sig) = thinking_signature {
                                    blocks.push(json!({ "type": "redacted_thinking", "data": sig }));
                                }
                            } else if !thinking.trim().is_empty() {
                                if let Some(sig) = thinking_signature {
                                    if !sig.trim().is_empty() {
                                        blocks.push(json!({
                                            "type": "thinking",
                                            "thinking": thinking,
                                            "signature": sig
                                        }));
                                    } else {
                                        blocks.push(json!({ "type": "text", "text": thinking }));
                                    }
                                } else {
                                    blocks.push(json!({ "type": "text", "text": thinking }));
                                }
                            }
                        }
                        MessageContent::ToolCall(tc) => {
                            blocks.push(json!({
                                "type": "tool_use",
                                "id": tc.id,
                                "name": tc.name,
                                "input": tc.arguments
                            }));
                        }
                        _ => {}
                    }
                }
                if !blocks.is_empty() {
                    result.push(json!({ "role": "assistant", "content": blocks }));
                }
                i += 1;
            }
            "toolResult" => {
                let mut tool_results: Vec<Value> = Vec::new();
                while i < transformed.len() && transformed[i].role == "toolResult" {
                    let tr = &transformed[i];
                    let tool_call_id = tr.tool_call_id.clone().unwrap_or_default();
                    let text_content: String = tr
                        .content_blocks
                        .iter()
                        .filter_map(|b| if let MessageContent::Text { text } = b { Some(text.as_str()) } else { None })
                        .collect::<Vec<_>>()
                        .join("\n");

                    let images: Vec<Value> = tr
                        .content_blocks
                        .iter()
                        .filter_map(|b| {
                            if let MessageContent::Image { base64, media_type, .. } = b {
                                Some(json!({
                                    "type": "image",
                                    "source": {
                                        "type": "base64",
                                        "media_type": media_type.as_deref().unwrap_or("image/jpeg"),
                                        "data": base64.as_deref().unwrap_or("")
                                    }
                                }))
                            } else {
                                None
                            }
                        })
                        .collect();

                    let content: Value = if images.is_empty() {
                        json!(text_content)
                    } else {
                        let mut parts = vec![json!({ "type": "text", "text": text_content })];
                        parts.extend(images);
                        json!(parts)
                    };

                    tool_results.push(json!({
                        "type": "tool_result",
                        "tool_use_id": tool_call_id,
                        "content": content,
                        "is_error": tr.is_error.unwrap_or(false)
                    }));
                    i += 1;
                }
                if !tool_results.is_empty() {
                    result.push(json!({ "role": "user", "content": tool_results }));
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    // A rolling cache breakpoint on the newest message: Anthropic only reads a
    // cache back from an explicit breakpoint, so without this every turn
    // re-processed the whole conversation.
    if let Some(last) = result.last_mut() {
        let mark = json!({ "type": "ephemeral" });
        match last.get_mut("content") {
            Some(Value::String(text)) if !text.is_empty() => {
                let text = std::mem::take(text);
                last["content"] = json!([{ "type": "text", "text": text, "cache_control": mark }]);
            }
            Some(Value::Array(blocks)) => {
                if let Some(Value::Object(b)) = blocks.last_mut() {
                    b.insert("cache_control".into(), mark);
                }
            }
            _ => {}
        }
    }
    result
}

pub(super) fn convert_tools(context: &Context) -> Option<Vec<AnthropicTool>> {
    let tools = context.tools.as_ref()?;
    if tools.is_empty() {
        return None;
    }
    let count = tools.len();
    Some(
        tools
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let name = t.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let description = t.get("description").and_then(|v| v.as_str()).map(|s| s.to_string());
                let parameters = t.get("parameters").cloned().unwrap_or(json!({"type": "object", "properties": {}}));
                AnthropicTool {
                    name,
                    description,
                    input_schema: parameters,
                    // The tool list barely changes within a session — mark the
                    // last tool as a cache breakpoint so the whole (large)
                    // tool-schema block gets cached along with the system
                    // prompt instead of re-sent/re-processed every turn.
                    cache_control: if i == count - 1 { Some(json!({ "type": "ephemeral" })) } else { None },
                }
            })
            .collect(),
    )
}
