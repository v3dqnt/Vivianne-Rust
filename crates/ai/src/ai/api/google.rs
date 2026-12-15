//! Google Generative AI — streaming implementation
//! Translated from packages/ai/src/api/google-generative-ai.ts
//!
//! Calls: POST https://generativelanguage.googleapis.com/v1beta/models/{model}:streamGenerateContent?alt=sse

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use futures::StreamExt;
use serde_json::{json, Value};
use crate::events::Events;

use crate::ai::types::{AssistantMessage, Context, MessageContent, StreamTokenEvent, ToolCall, Usage};
use crate::ai::api::google_shared::{
    convert_messages, convert_tools, is_gemini3_flash_model, is_gemini3_pro_model, is_gemma4_model,
    map_stop_reason, map_tool_choice, retain_thought_signature, is_thinking_part, GoogleThinkingLevel,
};

mod stream;
use stream::*;

// ── Thinking configuration ────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum GoogleThinkingConfig {
    /// Model-level thinking with a token budget (-1 = dynamic, 0 = disabled)
    Budget(i32),
    /// Gemini 3+ level-based thinking
    Level(GoogleThinkingLevel),
    /// Disabled
    Disabled,
}

#[derive(Debug, Clone, Default)]
pub struct GoogleThinkingOptions {
    pub enabled: bool,
    pub config: Option<GoogleThinkingConfig>,
}

/// Options for the Google Generative AI streaming call.
#[derive(Debug, Clone, Default)]
pub struct GoogleOptions {
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub thinking: Option<GoogleThinkingOptions>,
    pub tool_choice: Option<String>,
    pub timeout_ms: Option<u64>,
}

// ── Counter for generating unique tool call IDs ───────────────────────────────

static TOOL_CALL_COUNTER: AtomicU64 = AtomicU64::new(0);

fn next_tool_call_id(name: &str) -> String {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let n = TOOL_CALL_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{name}_{ts}_{n}")
}

// ── Build request body ────────────────────────────────────────────────────────

fn build_request_body(
    model_id: &str,
    model_provider: &str,
    model_api: &str,
    model_reasoning: bool,
    context: &Context,
    options: &GoogleOptions,
) -> Value {
    let contents = convert_messages(model_id, model_provider, model_api, context);

    let mut body = serde_json::Map::new();
    body.insert("contents".to_string(), json!(contents));

    let mut config = serde_json::Map::new();

    if let Some(temp) = options.temperature {
        config.insert("temperature".to_string(), json!(temp));
    }
    if let Some(max) = options.max_tokens {
        config.insert("maxOutputTokens".to_string(), json!(max));
    }
    if let Some(ref sp) = context.system_prompt {
        body.insert(
            "systemInstruction".to_string(),
            json!({ "parts": [{ "text": sp }] }),
        );
    }

    // Tools
    let tools_json = context.tools.as_ref().and_then(|t| {
        if t.is_empty() {
            None
        } else {
            convert_tools(t, false)
        }
    });
    if let Some(tools) = tools_json {
        body.insert("tools".to_string(), tools);

        // Tool choice config
        if let Some(ref tc) = options.tool_choice {
            let mode = map_tool_choice(tc);
            body.insert(
                "toolConfig".to_string(),
                json!({ "functionCallingConfig": { "mode": mode } }),
            );
        }
    }

    // Thinking config
    if model_reasoning {
        if let Some(ref thinking) = options.thinking {
            if thinking.enabled {
                let mut tc = json!({ "includeThoughts": true });
                if let Some(ref cfg) = thinking.config {
                    match cfg {
                        GoogleThinkingConfig::Budget(budget) => {
                            tc["thinkingBudget"] = json!(budget);
                        }
                        GoogleThinkingConfig::Level(level) => {
                            tc["thinkingLevel"] = json!(level.as_str());
                        }
                        GoogleThinkingConfig::Disabled => {
                            // handled below
                        }
                    }
                }
                config.insert("thinkingConfig".to_string(), tc);
            } else {
                // Disabled thinking — pick the right config per model
                let disabled_config = if is_gemini3_pro_model(model_id) {
                    json!({ "thinkingLevel": "LOW" })
                } else if is_gemini3_flash_model(model_id) || is_gemma4_model(model_id) {
                    json!({ "thinkingLevel": "MINIMAL" })
                } else {
                    json!({ "thinkingBudget": 0 })
                };
                config.insert("thinkingConfig".to_string(), disabled_config);
            }
        }
    }

    body.insert("generationConfig".to_string(), Value::Object(config));

    Value::Object(body)
}

// ── SSE helpers ───────────────────────────────────────────────────────────────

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
            return None;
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
        }
        None
    }
}

// ── Main entry point ──────────────────────────────────────────────────────────

/// The Google model a request is for.
#[derive(Debug, Clone)]
pub struct GoogleModel {
    pub id: String,
    pub provider: String,
    pub api: String,
    pub reasoning: bool,
}

/// Stream a request to Google Generative AI, emitting `ai-stream-token` events.
pub async fn stream(
    app: Events,
    stream_id: String,
    model: GoogleModel,
    base_url: Option<String>,
    context: Context,
    options: GoogleOptions,
) {
    let stream_id_clone = stream_id.clone();
    let result = stream_inner(app.clone(), stream_id.clone(), model, base_url, context, options).await;

    if let Err(e) = result {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let error_msg = AssistantMessage {
            role: "assistant".to_string(),
            content: vec![],
            api: "google-generative-ai".to_string(),
            provider: "google".to_string(),
            model: String::new(),
            usage: Usage::default(),
            stop_reason: "error".to_string(),
            error_message: Some(e),
            timestamp: ts,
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
    model: GoogleModel,
    base_url: Option<String>,
    context: Context,
    options: GoogleOptions,
) -> Result<(), String> {
    let api_key = options
        .api_key
        .clone()
        .ok_or_else(|| "No API key for provider: google-generative-ai".to_string())?;

    let base = base_url
        .as_deref()
        .unwrap_or("https://generativelanguage.googleapis.com");
    // The key goes in a header, never the address: an address ends up in error text, logs and proxies.
    let url = format!(
        "{}/v1beta/models/{}:streamGenerateContent?alt=sse",
        base.trim_end_matches('/'),
        urlencoding_encode(&model.id),
    );

    let body = build_request_body(&model.id, &model.provider, &model.api, model.reasoning, &context, &options);
    let body_json = serde_json::to_string(&body).map_err(|e| e.to_string())?;

    let client = crate::ai::http::client();
    let mut req = client
        .post(&url)
        .header("content-type", "application/json")
        .header("x-goog-api-key", api_key.as_str());

    if let Some(ref hdrs) = options.headers {
        for (k, v) in hdrs {
            req = req.header(k.as_str(), v.as_str());
        }
    }

    if let Some(ms) = options.timeout_ms {
        req = req.timeout(std::time::Duration::from_millis(ms));
    }

    let resp = req.body(body_json).send().await.map_err(|e| e.without_url().to_string())?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Google API error {}: {}", status, body));
    }

    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    let mut output = AssistantMessage {
        role: "assistant".to_string(),
        content: vec![],
        api: "google-generative-ai".to_string(),
        provider: model.provider.clone(),
        model: model.id.clone(),
        usage: Usage::default(),
        stop_reason: "stop".to_string(),
        error_message: None,
        timestamp: ts,
        diagnostics: None,
    };

    let mut sse_state = SseState::default();
    let mut buffer = String::new();
    let mut current_block: Option<CurrentBlock> = None;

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
            if buffer.as_bytes().get(nl_idx) == Some(&b'\r')
                && buffer.as_bytes().get(nl_idx + 1) == Some(&b'\n')
            {
                end = nl_idx + 2;
            }
            let line = buffer[..nl_idx].to_string();
            buffer.drain(..end);

            if let Some((_event, data)) = sse_state.feed_line(&line) {
                if data == "[DONE]" {
                    continue;
                }
                let parsed: Value = match serde_json::from_str(&data) {
                    Ok(v) => v,
                    Err(_) => continue,
                };

                process_chunk(&app, &stream_id, &parsed, &mut output, &mut current_block)?;
            }
        }
    }

    // Flush remaining SSE
    if let Some((_event, data)) = sse_state.flush() {
        if !data.is_empty() && data != "[DONE]" {
            if let Ok(parsed) = serde_json::from_str::<Value>(&data) {
                let _ = process_chunk(&app, &stream_id, &parsed, &mut output, &mut current_block);
            }
        }
    }

    // Close the last open block
    close_current_block(&app, &stream_id, &mut current_block, &mut output);

    // Final done event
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

// ── URL encoding helper (no external dep needed) ──────────────────────────────

pub(crate) fn urlencoding_encode(input: &str) -> String {
    let mut encoded = String::new();
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char);
            }
            _ => {
                encoded.push_str(&format!("%{:02X}", byte));
            }
        }
    }
    encoded
}
