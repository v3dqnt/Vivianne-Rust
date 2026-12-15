//! openai_completions.rs — OpenAI Chat Completions API streaming implementation.
//!
//! Endpoint:  POST https://api.openai.com/v1/chat/completions
//! Protocol:  SSE (`data: {...}\n\n`)
//!
//! Reuses types from `openai_shared`. Also handles OpenAI-compatible
//! endpoints (Azure OpenAI, local models, etc.) when called with a
//! custom base_url.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use futures::StreamExt;
use serde_json::Value;
use crate::events::Events;

use crate::ai::api::openai_prompt_cache::clamp_openai_prompt_cache_key;
use crate::ai::api::openai_shared::{
    map_stop_reason, parse_sse_data, resolve_api_key, ChatCompletionChunk,
    ChatCompletionRequest, ChatMessage, ChatMessageContent, ChatTool, ChatToolCall,
    ChatToolDefinition, ContentPart, ImageUrl, StreamOptions as StreamOptsBody,
};
use crate::ai::api::transform_messages::{transform_messages, TransformOptions};
use crate::ai::types::{
    AssistantMessage, Context, CostBreakdown, MessageContent, StreamTokenEvent, ToolCall, Usage,
};
use crate::ai::utils::{format_provider_error, normalize_provider_error, strip_leaked_tool_call_json};

mod messages;
use messages::*;

mod chunks;
use chunks::*;

// ─── Options ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenAICompletionsOptions {
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub api_key: Option<String>,
    pub cache_retention: Option<String>,
    pub session_id: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub timeout_ms: Option<u64>,
    pub max_retries: Option<u32>,
    pub reasoning_effort: Option<String>,
    pub tool_choice: Option<Value>,
    /// Passed through as `chat_template_kwargs` (llama.cpp server only).
    pub chat_template_kwargs: Option<Value>,
}

// ─── Request builder ─────────────────────────────────────────────────────────

fn build_request_body(
    model_id: &str,
    context: &Context,
    options: &OpenAICompletionsOptions,
) -> ChatCompletionRequest {
    let messages = build_chat_messages(context);
    let tools = context
        .tools
        .as_ref()
        .map(|t| build_chat_tools(t))
        .filter(|t| !t.is_empty());

    ChatCompletionRequest {
        model: model_id.to_string(),
        messages,
        stream: true,
        stream_options: Some(StreamOptsBody { include_usage: true }),
        max_tokens: None,
        max_completion_tokens: options.max_tokens,
        temperature: options.temperature,
        tools,
        tool_choice: options.tool_choice.as_ref().and_then(|tc| {
            serde_json::from_value(tc.clone()).ok()
        }),
        reasoning_effort: options.reasoning_effort.clone(),
        prompt_cache_key: clamp_openai_prompt_cache_key(
            options.session_id.as_deref(),
        ),
        mistral_prompt_cache_key: None,
        prompt_mode: None,
        mistral_reasoning_effort: None,
        max_tokens_camel: None,
        tool_choice_camel: None,
        chat_template_kwargs: options.chat_template_kwargs.clone(),
    }
}

// ─── SSE parsing helpers ─────────────────────────────────────────────────────

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn parse_usage_from_chunk(usage: &crate::ai::api::openai_shared::CompletionUsage) -> Usage {
    let prompt = usage.prompt();
    let completion = usage.completion();
    let cached = usage
        .prompt_tokens_details
        .as_ref()
        .map(|d| d.cached())
        .unwrap_or(0);
    let input = prompt.saturating_sub(cached);
    Usage {
        input,
        output: completion,
        cache_read: cached,
        cache_write: 0,
        total_tokens: usage.total(),
        cost: Some(CostBreakdown {
            input: 0.0,
            output: 0.0,
            cache_read: 0.0,
            cache_write: 0.0,
            total: 0.0,
        }),
    }
}

// ─── Streaming state ─────────────────────────────────────────────────────────

/// Holds in-progress tool call accumulators keyed by stream index.
#[derive(Default)]
#[allow(dead_code)]
struct StreamState {
    text: String,
    /// Accumulated reasoning-channel text. Streamed live to the frontend as
    /// thinking deltas, and also used as a fallback answer when a model
    /// streams its whole reply via `reasoning`/`reasoning_content` and
    /// leaves the normal `content` field empty.
    reasoning: String,
    /// Splits `<think>` tags out of the plain `content` stream — the
    /// convention many reasoning-model deployments on this wire format use
    /// (NVIDIA NIM, self-hosted vLLM/Ollama, etc.) instead of the
    /// `reasoning_content` extension above. See `ThinkTagParser`.
    think_parser: crate::ai::utils::ThinkTagParser,
    text_started: bool,
    /// partial_args per tool-call stream index
    tool_partial_args: HashMap<u32, String>,
    /// finalized tool calls indexed by stream index
    tool_calls: HashMap<u32, ToolCall>,
    stop_reason: String,
    error_message: Option<String>,
    has_finish_reason: bool,
}

// ─── Main streaming entry point ───────────────────────────────────────────────

/// Stream chat completions from any OpenAI-compatible endpoint.
///
/// - `base_url`: e.g. `"https://api.openai.com/v1"` or custom
/// - Emits `ai-stream-token` Tauri events during the stream.
/// - Returns the final `AssistantMessage` when done.
pub async fn stream_chat_completions(
    app: Events,
    stream_id: String,
    base_url: &str,
    model_id: &str,
    provider: &str,
    context: Context,
    options: OpenAICompletionsOptions,
) -> AssistantMessage {
    let emit_err = |msg: &str| {
        let err_msg = make_error_message(model_id, provider, "openai-completions", msg);
        let event = StreamTokenEvent {
            stream_id: stream_id.clone(),
            delta: String::new(),
            done: true,
            message: Some(err_msg.clone()),
            is_thinking: false,
        };
        let _ = app.emit("ai-stream-token", &event);
        err_msg
    };

    let api_key = match resolve_api_key(
        provider,
        options.api_key.as_deref(),
        options.headers.as_ref(),
    ) {
        Ok(k) => k,
        Err(e) => {
            return emit_err(&e);
        }
    };

    // Build reqwest client
    let mut header_map = reqwest::header::HeaderMap::new();
    header_map.insert(
        reqwest::header::AUTHORIZATION,
        reqwest::header::HeaderValue::from_str(&format!("Bearer {}", api_key))
            .unwrap_or_else(|_| reqwest::header::HeaderValue::from_static("Bearer invalid")),
    );
    header_map.insert(
        reqwest::header::CONTENT_TYPE,
        reqwest::header::HeaderValue::from_static("application/json"),
    );
    // OpenRouter identifies the CALLING APPLICATION by these two headers —
    // they're how a request gets attributed to an app in its `/apps`
    // directory and its per-app analytics/rankings. Without them, OpenRouter
    // sees an anonymous API call with no known app behind it.
    //
    // That's exactly what breaks a model gated as "only available on agentic
    // harnesses" (e.g. thinkingmachines/inkling:free): OpenRouter's gate for
    // that restriction checks whether the request carries a recognized app
    // identity, not just whether `tools` is present in the body. Sending
    // these unconditionally is harmless for every other provider and every
    // other model — a base_url that isn't OpenRouter's API simply ignores
    // unknown headers — so there's no need to gate this on `provider`.
    header_map.insert(
        reqwest::header::HeaderName::from_static("http-referer"),
        reqwest::header::HeaderValue::from_static("https://github.com/v3dqnt/vivianne"),
    );
    header_map.insert(
        reqwest::header::HeaderName::from_static("x-title"),
        reqwest::header::HeaderValue::from_static("Vivianne"),
    );
    if let Some(ref custom) = options.headers {
        for (k, v) in custom {
            if let (Ok(name), Ok(val)) = (
                reqwest::header::HeaderName::from_bytes(k.as_bytes()),
                reqwest::header::HeaderValue::from_str(v),
            ) {
                header_map.insert(name, val);
            }
        }
    }

    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let client = crate::ai::http::client();

    // OpenRouter's low-credit 402 tells you exactly how many tokens you can
    // afford ("You requested up to 4096 tokens, but can only afford 38.") —
    // retry once at that budget instead of just failing outright, since a
    // fixed max_tokens clamp can't know the account's actual balance.
    let mut attempt_options = options.clone();
    let mut retried_for_credits = false;
    let (status, response) = loop {
        let body = build_request_body(model_id, &context, &attempt_options);
        let mut rb = client.post(&url).headers(header_map.clone()).json(&body);
        if let Some(ms) = attempt_options.timeout_ms {
            rb = rb.timeout(std::time::Duration::from_millis(ms));
        }
        let request = rb.build();
        let request = match request {
            Ok(r) => r,
            Err(e) => return emit_err(&e.to_string()),
        };
        let response = match client.execute(request).await {
            Ok(r) => r,
            Err(e) => return emit_err(&e.to_string()),
        };
        let status = response.status();

        if status.as_u16() == 402 && !retried_for_credits {
            let body_text = response.text().await.unwrap_or_default();
            if let Some(affordable) = parse_openrouter_affordable_tokens(&body_text) {
                if affordable > 0 {
                    retried_for_credits = true;
                    attempt_options.max_tokens = Some(affordable);
                    continue;
                }
            }
            let norm = normalize_provider_error(Some(402), Some(body_text), "HTTP 402".to_string());
            let msg = format_provider_error(&norm, Some("OpenAI API error"));
            return emit_err(&msg);
        }

        break (status, response);
    };

    if !status.is_success() {
        let body_text = response.text().await.unwrap_or_default();
        // A 402 that's STILL happening after retrying at the account's own
        // stated affordable budget means the balance is exhausted, not just
        // the request being too greedy — say that plainly instead of a raw
        // JSON dump.
        if retried_for_credits && status.as_u16() == 402 {
            return emit_err(&format!(
                "{provider}: out of credits — even a reduced-size request was rejected. \
                Add credits or switch to a different model/provider."
            ));
        }
        // Some OpenAI-compatible backends proxy requests through named
        // serverless "Functions" and report failures as RFC 7807 Problem
        // Details (`{"status":...,"detail":"Function id 'X': <state> ..."}`)
        // instead of the usual `{"error":{"message":...}}` shape. These
        // aren't request-fixable — no retry or prompt change helps — they
        // mean the specific backend instance behind the selected model is
        // unhealthy on the provider's own side. Say that plainly.
        if let Some(detail) = parse_function_state_error(&body_text) {
            return emit_err(&format!(
                "{provider}: this model's backend is currently unavailable ({detail}). \
                Retrying won't help — try a different model, or check that backend's status and try again once it's healthy."
            ));
        }
        let norm = normalize_provider_error(
            Some(status.as_u16()),
            Some(body_text),
            format!("HTTP {}", status),
        );
        let msg = format_provider_error(&norm, Some("OpenAI API error"));
        return emit_err(&msg);
    }

    // Stream SSE bytes
    let mut output = AssistantMessage {
        role: "assistant".to_string(),
        content: Vec::new(),
        api: "openai-completions".to_string(),
        provider: provider.to_string(),
        model: model_id.to_string(),
        usage: Usage::default(),
        stop_reason: "stop".to_string(),
        error_message: None,
        timestamp: now_millis(),
        diagnostics: None,
    };

    let mut state = StreamState {
        stop_reason: "stop".to_string(),
        ..Default::default()
    };

    let mut byte_stream = response.bytes_stream();
    // Bytes, not a String: a network chunk can end in the middle of a
    // multi-byte UTF-8 character, and decoding each chunk on its own dropped
    // any such chunk whole — every token in it, including tool-call JSON, for
    // any reply with non-ASCII text in it. Lines are only decoded once
    // complete, and a newline byte can never occur inside a multi-byte
    // sequence, so splitting on it first is safe.
    let mut buffer: Vec<u8> = Vec::new();

    'outer: loop {
        match byte_stream.next().await {
            None => break,
            Some(Err(e)) => {
                state.stop_reason = "error".to_string();
                state.error_message = Some(e.to_string());
                break;
            }
            Some(Ok(chunk)) => {
                buffer.extend_from_slice(&chunk);

                // Process complete lines
                let mut consumed = 0;
                while let Some(offset) = buffer[consumed..].iter().position(|b| *b == b'\n') {
                    let line = String::from_utf8_lossy(&buffer[consumed..consumed + offset]).into_owned();
                    consumed += offset + 1;

                    if let Some(data) = parse_sse_data(&line) {
                        // A chunk that does not parse is skipped; the stream goes on.
                        if let Ok(chunk) = serde_json::from_str::<ChatCompletionChunk>(data) {
                            process_chunk(&chunk, &mut state, &mut output, &app, &stream_id);
                        }
                    } else if line.starts_with('{') {
                        // Some providers (e.g. OpenRouter) return a JSON error object
                        // as the response body even on HTTP 200. Surface it immediately.
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                            if let Some(msg) = v.get("error")
                                .and_then(|e| e.get("message"))
                                .and_then(|m| m.as_str())
                            {
                                state.stop_reason = "error".to_string();
                                state.error_message = Some(msg.to_string());
                                break 'outer;
                            }
                        }
                    }
                }
                // One drain per chunk rather than a copy of the remainder per
                // line, which made a long stream quadratic in its length.
                buffer.drain(..consumed);
            }
        }
    }

    // Finalize tool calls into output.content
    finalize_output(&mut output, &state);

    output.stop_reason = final_stop_reason(&state);
    output.error_message = state.error_message.clone();

    // Emit final done event
    let event = StreamTokenEvent {
        stream_id: stream_id.clone(),
        delta: String::new(),
        done: true,
        message: Some(output.clone()),
        is_thinking: false,
    };
    let _ = app.emit("ai-stream-token", &event);

    output
}


#[cfg(test)]
#[path = "openai_completions_credit_retry_tests.rs"]
mod credit_retry_tests;

#[cfg(test)]
#[path = "openai_completions_function_state_error_tests.rs"]
mod function_state_error_tests;

/// The wire handling, against streams shaped like what OpenAI-compatible
/// hosts (Nebius Token Factory serving Nemotron among them) send. Replace
/// these with recorded streams when a live key is at hand.
#[cfg(test)]
#[path = "openai_completions_stream_fixture_tests.rs"]
mod stream_fixture_tests;
