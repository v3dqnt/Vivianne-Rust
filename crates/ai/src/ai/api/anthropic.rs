//! Anthropic Messages API — streaming implementation
//! Translated from packages/ai/src/api/anthropic-messages.ts

use std::collections::HashMap;

use futures::StreamExt;
use serde::Serialize;
use serde_json::{json, Value};
use crate::events::Events;

use crate::ai::types::{AssistantMessage, Context, MessageContent, StreamTokenEvent, ToolCall, Usage};

mod convert;
use convert::*;

mod events;
use events::*;

// ── Request / Response shapes ─────────────────────────────────────────────────

#[derive(Debug, Serialize)]
struct AnthropicSystemBlock {
    #[serde(rename = "type")]
    kind: String,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_control: Option<Value>,
}

#[derive(Debug, Serialize)]
struct AnthropicTool {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    input_schema: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_control: Option<Value>,
}

#[derive(Debug, Serialize)]
struct AnthropicRequest {
    model: String,
    messages: Vec<Value>,
    max_tokens: u32,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<Vec<AnthropicSystemBlock>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<AnthropicTool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    metadata: Option<Value>,
}

/// Options for the Anthropic streaming call.
#[derive(Debug, Clone, Default)]
pub struct AnthropicOptions {
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub thinking_enabled: Option<bool>,
    pub thinking_budget_tokens: Option<u32>,
    pub tool_choice: Option<String>,
    pub timeout_ms: Option<u64>,
}

// ── SSE parsing helpers ───────────────────────────────────────────────────────

#[derive(Debug, Default)]
struct SseState {
    event: Option<String>,
    data: Vec<String>,
}

impl SseState {
    fn flush(&mut self) -> Option<(String, String)> {
        let data = self.data.join("\n");
        let event = self.event.take().unwrap_or_default();
        self.data.clear();
        if event.is_empty() && data.is_empty() {
            None
        } else {
            Some((event, data))
        }
    }

    fn feed_line(&mut self, line: &str) -> Option<(String, String)> {
        if line.is_empty() {
            return self.flush();
        }
        if line.starts_with(':') {
            return None; // comment
        }
        if let Some(idx) = line.find(':') {
            let field = &line[..idx];
            let mut value = &line[idx + 1..];
            if value.starts_with(' ') {
                value = &value[1..];
            }
            match field {
                "event" => self.event = Some(value.to_string()),
                "data" => self.data.push(value.to_string()),
                _ => {}
            }
        } else {
            // field with no value
            match line {
                "event" => self.event = Some(String::new()),
                "data" => self.data.push(String::new()),
                _ => {}
            }
        }
        None
    }
}

// ── Streaming block tracker ────────────────────────────────────────────────────

#[derive(Debug)]
#[allow(dead_code)]
enum Block {
    Text {
        text: String,
        index: usize,
        content_index: usize,
    },
    Thinking {
        thinking: String,
        thinking_signature: String,
        index: usize,
        content_index: usize,
    },
    ToolCall {
        id: String,
        name: String,
        partial_json: String,
        index: usize,
        content_index: usize,
    },
}

impl Block {
    fn api_index(&self) -> usize {
        match self {
            Block::Text { index, .. } => *index,
            Block::Thinking { index, .. } => *index,
            Block::ToolCall { index, .. } => *index,
        }
    }
}

// ── Main streaming function ───────────────────────────────────────────────────

/// Stream a request to the Anthropic Messages API, emitting Tauri `ai-stream-token` events.
pub async fn stream(
    app: Events,
    stream_id: String,
    model_id: String,
    provider: String,
    base_url: Option<String>,
    context: Context,
    options: AnthropicOptions,
) {
    let stream_id_clone = stream_id.clone();
    let result = stream_inner(app.clone(), stream_id.clone(), model_id, provider, base_url, context, options).await;

    if let Err(e) = result {
        let error_msg = AssistantMessage {
            role: "assistant".to_string(),
            content: vec![],
            api: "anthropic-messages".to_string(),
            provider: "anthropic".to_string(),
            model: String::new(),
            usage: Usage::default(),
            stop_reason: "error".to_string(),
            error_message: Some(e),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            diagnostics: None,
        };
        let _ = app.emit(
            "ai-stream-token",
            StreamTokenEvent {
                stream_id: stream_id_clone,
                delta: String::new(),
                done: true,
                message: Some(error_msg),
                is_thinking: false,
            },
        );
    }
}

async fn stream_inner(
    app: Events,
    stream_id: String,
    model_id: String,
    provider: String,
    base_url: Option<String>,
    context: Context,
    options: AnthropicOptions,
) -> Result<(), String> {
    let api_key = options.api_key.clone().ok_or_else(|| format!("No API key for provider: {provider}"))?;
    let base = base_url.as_deref().unwrap_or("https://api.anthropic.com");
    let url = format!("{}/v1/messages", base.trim_end_matches('/'));

    let messages = convert_messages(&context, &provider, &model_id);
    let tools = convert_tools(&context);

    // System prompt — marked as a cache breakpoint: it's the largest, most
    // stable part of every request in a session (directive + skills +
    // workspace + project docs), so caching it is the single biggest lever
    // for cutting repeat-request token cost. Anthropic caches everything up
    // to and including the marked block.
    let system = context.system_prompt.as_ref().map(|sp| {
        vec![AnthropicSystemBlock {
            kind: "text".to_string(),
            text: sp.clone(),
            cache_control: Some(json!({ "type": "ephemeral" })),
        }]
    });

    let thinking = if options.thinking_enabled == Some(true) {
        let budget = options.thinking_budget_tokens.unwrap_or(1024);
        Some(json!({ "type": "enabled", "budget_tokens": budget }))
    } else if options.thinking_enabled == Some(false) {
        Some(json!({ "type": "disabled" }))
    } else {
        None
    };

    let tool_choice = options.tool_choice.as_ref().map(|tc| json!({ "type": tc }));

    let req_body = AnthropicRequest {
        model: model_id.clone(),
        messages,
        max_tokens: options.max_tokens.unwrap_or(4096),
        stream: true,
        system,
        temperature: if thinking.is_some() { None } else { options.temperature },
        tools,
        thinking,
        tool_choice,
        metadata: None,
    };

    let body_json = serde_json::to_string(&req_body).map_err(|e| e.to_string())?;

    let client = crate::ai::http::client();
    let mut req = client
        .post(&url)
        .header("content-type", "application/json")
        .header("x-api-key", &api_key)
        .header("anthropic-version", "2023-06-01")
        .header("anthropic-dangerous-direct-browser-access", "true");

    if let Some(ref hdrs) = options.headers {
        for (k, v) in hdrs {
            req = req.header(k.as_str(), v.as_str());
        }
    }

    if let Some(ms) = options.timeout_ms {
        req = req.timeout(std::time::Duration::from_millis(ms));
    }

    let resp = req.body(body_json).send().await.map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Anthropic API error {}: {}", status, body));
    }

    // Build output message skeleton
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    let mut output = AssistantMessage {
        role: "assistant".to_string(),
        content: vec![],
        api: "anthropic-messages".to_string(),
        provider: provider.clone(),
        model: model_id.clone(),
        usage: Usage::default(),
        stop_reason: "stop".to_string(),
        error_message: None,
        timestamp: ts,
        diagnostics: None,
    };

    let mut sse_state = SseState::default();
    let mut buffer = String::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut saw_message_start = false;
    let mut saw_message_stop = false;

    let mut byte_stream = resp.bytes_stream();

    while let Some(chunk) = byte_stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&chunk);
        buffer.push_str(&text);

        loop {
            let lf = buffer.find('\n');
            let cr = buffer.find('\r');
            let nl_idx = match (lf, cr) {
                (None, None) => break,
                (Some(l), None) => l,
                (None, Some(r)) => r,
                (Some(l), Some(r)) => l.min(r),
            };

            let mut end = nl_idx + 1;
            if buffer.as_bytes().get(nl_idx) == Some(&b'\r') && buffer.as_bytes().get(nl_idx + 1) == Some(&b'\n') {
                end = nl_idx + 2;
            }

            let line = buffer[..nl_idx].to_string();
            buffer.drain(..end);

            if let Some((event, data)) = sse_state.feed_line(&line) {
                if event == "error" {
                    return Err(data);
                }

                let is_msg_event = matches!(
                    event.as_str(),
                    "message_start"
                        | "message_delta"
                        | "message_stop"
                        | "content_block_start"
                        | "content_block_delta"
                        | "content_block_stop"
                );
                if !is_msg_event {
                    continue;
                }

                let parsed: Value = match serde_json::from_str(&data) {
                    Ok(v) => v,
                    Err(e) => return Err(format!("SSE parse error: {e}: {data}")),
                };

                process_event(&app, &stream_id, &parsed, &mut output, &mut blocks, &mut saw_message_start, &mut saw_message_stop)?;
            }
        }
    }

    // Flush any remaining SSE state
    if let Some((_event, data)) = sse_state.flush() {
        if !data.is_empty() {
            if let Ok(parsed) = serde_json::from_str::<Value>(&data) {
                let _ = process_event(&app, &stream_id, &parsed, &mut output, &mut blocks, &mut saw_message_start, &mut saw_message_stop);
            }
        }
    }

    if saw_message_start && !saw_message_stop {
        return Err("Anthropic stream ended before message_stop".to_string());
    }

    // Emit final done event
    let _ = app.emit(
        "ai-stream-token",
        StreamTokenEvent {
            stream_id: stream_id.clone(),
            delta: String::new(),
            done: true,
            message: Some(output),
            is_thinking: false,
        },
    );

    Ok(())
}

