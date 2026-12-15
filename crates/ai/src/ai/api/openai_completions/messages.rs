//! Part of `openai_completions.rs`.

use super::*;

// ─── Message building ────────────────────────────────────────────────────────

/// Convert our internal Message list to the OpenAI `messages` array.
pub(super) fn build_chat_messages(context: &Context) -> Vec<ChatMessage> {
    let opts = TransformOptions {
        supports_images: true,
        target_provider: String::new(),
        target_api: "openai-completions".to_string(),
        target_model_id: String::new(),
        normalize_tool_call_id: None,
    };
    let transformed = transform_messages(context.messages.clone(), &opts);
    let mut out: Vec<ChatMessage> = Vec::new();

    // System prompt first
    if let Some(ref sp) = context.system_prompt {
        out.push(ChatMessage {
            role: "system".to_string(),
            content: ChatMessageContent::Text(sp.clone()),
            tool_call_id: None,
            tool_calls: None,
            name: None,
        });
    }

    for msg in transformed {
        match msg.role.as_str() {
            "user" => {
                if let Some(ref text) = msg.text {
                    out.push(ChatMessage {
                        role: "user".to_string(),
                        content: ChatMessageContent::Text(text.clone()),
                        tool_call_id: None,
                        tool_calls: None,
                        name: None,
                    });
                } else if !msg.content_blocks.is_empty() {
                    let parts: Vec<ContentPart> = msg
                        .content_blocks
                        .iter()
                        .filter_map(|b| match b {
                            MessageContent::Text { text } => {
                                Some(ContentPart::Text { text: text.clone() })
                            }
                            MessageContent::Image { url, base64, media_type } => {
                                let url_str = if let (Some(mt), Some(b64)) =
                                    (media_type, base64)
                                {
                                    format!("data:{};base64,{}", mt, b64)
                                } else {
                                    url.clone().unwrap_or_default()
                                };
                                Some(ContentPart::ImageUrl {
                                    image_url: ImageUrl {
                                        url: url_str,
                                        detail: Some("auto".to_string()),
                                    },
                                })
                            }
                            _ => None,
                        })
                        .collect();
                    if !parts.is_empty() {
                        out.push(ChatMessage {
                            role: "user".to_string(),
                            content: ChatMessageContent::Parts(parts),
                            tool_call_id: None,
                            tool_calls: None,
                            name: None,
                        });
                    }
                }
            }

            "assistant" => {
                let mut text_content = String::new();
                let mut tool_calls: Vec<ChatToolCall> = Vec::new();

                for block in &msg.content_blocks {
                    match block {
                        MessageContent::Text { text } => {
                            text_content.push_str(text);
                        }
                        MessageContent::ToolCall(tc) => {
                            let args_str = serde_json::to_string(&tc.arguments)
                                .unwrap_or_else(|_| "{}".to_string());
                            tool_calls.push(ChatToolCall {
                                id: Some(tc.id.clone()),
                                kind: Some("function".to_string()),
                                function: Some(crate::ai::api::openai_shared::ToolCallFunction {
                                    name: Some(tc.name.clone()),
                                    arguments: Some(args_str),
                                }),
                                index: None,
                            });
                        }
                        _ => {}
                    }
                }

                let content = if text_content.is_empty() {
                    ChatMessageContent::Text(String::new())
                } else {
                    ChatMessageContent::Text(text_content)
                };

                out.push(ChatMessage {
                    role: "assistant".to_string(),
                    content,
                    tool_call_id: None,
                    tool_calls: if tool_calls.is_empty() {
                        None
                    } else {
                        Some(tool_calls)
                    },
                    name: None,
                });
            }

            "toolResult" => {
                let text: String = msg
                    .content_blocks
                    .iter()
                    .filter_map(|b| {
                        if let MessageContent::Text { text } = b {
                            Some(text.as_str())
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");

                out.push(ChatMessage {
                    role: "tool".to_string(),
                    content: ChatMessageContent::Text(text),
                    tool_call_id: msg.tool_call_id.clone(),
                    tool_calls: None,
                    name: msg.tool_name.clone(),
                });

                // OpenAI's `tool` role only accepts plain text — images from a tool
                // result (e.g. the computer tool's screenshot) can't go in the message
                // above, so surface them as a synthetic follow-up user message instead.
                // Without this, vision-capable models like gpt-4o never actually see
                // screenshots the agent takes.
                let images: Vec<ContentPart> = msg
                    .content_blocks
                    .iter()
                    .filter_map(|b| {
                        if let MessageContent::Image { url, base64, media_type } = b {
                            let url_str = if let (Some(mt), Some(b64)) = (media_type, base64) {
                                format!("data:{};base64,{}", mt, b64)
                            } else {
                                url.clone().unwrap_or_default()
                            };
                            Some(ContentPart::ImageUrl {
                                image_url: ImageUrl { url: url_str, detail: Some("auto".to_string()) },
                            })
                        } else {
                            None
                        }
                    })
                    .collect();
                if !images.is_empty() {
                    let mut parts = vec![ContentPart::Text {
                        text: "(Image from the tool call above)".to_string(),
                    }];
                    parts.extend(images);
                    out.push(ChatMessage {
                        role: "user".to_string(),
                        content: ChatMessageContent::Parts(parts),
                        tool_call_id: None,
                        tool_calls: None,
                        name: None,
                    });
                }
            }

            _ => {}
        }
    }

    out
}

/// Convert context tools to OpenAI tool definitions.
pub(super) fn build_chat_tools(tools: &[Value]) -> Vec<ChatTool> {
    tools
        .iter()
        .filter_map(|t| {
            let name = t.get("name")?.as_str()?.to_string();
            let description = t.get("description").and_then(|d| d.as_str()).map(String::from);
            let parameters = t
                .get("parameters")
                .or_else(|| t.get("input_schema"))
                .cloned()
                .unwrap_or_else(|| serde_json::json!({"type": "object", "properties": {}}));
            Some(ChatTool {
                kind: "function".to_string(),
                function: ChatToolDefinition {
                    name,
                    description,
                    parameters,
                    strict: None,
                },
                cache_control: None,
            })
        })
        .collect()
}
