//! Part of `openai_completions.rs`.

use super::*;

pub(super) fn process_chunk(
    chunk: &ChatCompletionChunk,
    state: &mut StreamState,
    output: &mut AssistantMessage,
    app: &Events,
    stream_id: &str,
) {
    for event in apply_chunk(chunk, state, output, stream_id) {
        let _ = app.emit("ai-stream-token", &event);
    }
}

/// The state change for one streamed chunk, and the events it produces. No
/// app handle, so the wire handling is testable against recorded streams.
pub(super) fn apply_chunk(
    chunk: &ChatCompletionChunk,
    state: &mut StreamState,
    output: &mut AssistantMessage,
    stream_id: &str,
) -> Vec<StreamTokenEvent> {
    let mut events: Vec<StreamTokenEvent> = Vec::new();
    // Update usage
    if let Some(ref usage) = chunk.usage {
        output.usage = parse_usage_from_chunk(usage);
    }

    let choice = match chunk.choices.as_ref().and_then(|c| c.first()) {
        Some(c) => c,
        None => return events,
    };

    // Choice-level usage fallback
    if chunk.usage.is_none() {
        if let Some(ref cu) = choice.usage {
            output.usage = parse_usage_from_chunk(cu);
        }
    }

    if let Some(ref fr) = choice.finish_reason {
        let (stop_reason, err_msg) = map_stop_reason(fr);
        state.stop_reason = stop_reason.to_string();
        state.error_message = err_msg;
        state.has_finish_reason = true;
    }

    let delta = match &choice.delta {
        Some(d) => d,
        None => return events,
    };

    // Text delta — routed through ThinkTagParser first so a deployment that
    // emits raw `<think>...</think>` chain-of-thought inline (rather than
    // via the reasoning_content/reasoning fields below) gets it classified
    // and streamed to the thinking UI instead of leaking into the visible
    // answer as literal tag text.
    if let Some(ref content) = delta.content {
        if !content.is_empty() {
            for (is_thinking, text) in state.think_parser.feed(content) {
                if is_thinking {
                    state.reasoning.push_str(&text);
                } else {
                    state.text.push_str(&text);
                }
                let event = StreamTokenEvent {
                    stream_id: stream_id.to_string(),
                    delta: text,
                    done: false,
                    message: None,
                    is_thinking,
                };
                events.push(event);
            }
        }
    }

    // Reasoning / thinking delta (non-standard fields). Some models (e.g. certain
    // OpenRouter coder/reasoning models) stream their entire answer through a
    // reasoning field and leave `content` empty, which otherwise renders as a
    // blank reply. Streamed live as a thinking chunk (is_thinking: true) so
    // callers can render it distinctly from the visible/spoken answer, and
    // also buffered so `finalize_output` can use it as a fallback answer if
    // the model never produced real content.
    let reasoning_delta = delta
        .reasoning_content
        .as_deref()
        .or(delta.reasoning.as_deref())
        .or(delta.reasoning_text.as_deref());
    if let Some(rtext) = reasoning_delta {
        if !rtext.is_empty() {
            state.reasoning.push_str(rtext);
            let event = StreamTokenEvent {
                stream_id: stream_id.to_string(),
                delta: rtext.to_string(),
                done: false,
                message: None,
                is_thinking: true,
            };
            events.push(event);
        }
    }

    // Tool call deltas
    if let Some(ref tool_calls) = delta.tool_calls {
        for tc_delta in tool_calls {
            let idx = tc_delta.index.unwrap_or(0);
            let entry = state.tool_calls.entry(idx).or_insert_with(|| ToolCall {
                id: tc_delta.id.clone().unwrap_or_default(),
                name: tc_delta
                    .function
                    .as_ref()
                    .and_then(|f| f.name.clone())
                    .unwrap_or_default(),
                arguments: serde_json::Value::Object(Default::default()),
                thought_signature: None,
            });

            // Update id / name if arriving in later chunks
            if entry.id.is_empty() {
                if let Some(ref id) = tc_delta.id {
                    entry.id = id.clone();
                }
            }
            if entry.name.is_empty() {
                if let Some(ref func) = tc_delta.function {
                    if let Some(ref name) = func.name {
                        entry.name = name.clone();
                    }
                }
            }

            if let Some(ref func) = tc_delta.function {
                if let Some(ref args) = func.arguments {
                    let partial = state
                        .tool_partial_args
                        .entry(idx)
                        .or_default();
                    partial.push_str(args);

                    // Try to parse partial JSON
                    if let Ok(v) = serde_json::from_str(partial) {
                        entry.arguments = v;
                    }
                }
            }
        }
    }
    events
}

/// How the turn ended. Some servers say "stop" even when they called tools;
/// with tool calls present it is a tool-call turn.
pub(super) fn final_stop_reason(state: &StreamState) -> String {
    if state.stop_reason == "stop" && !state.tool_calls.is_empty() {
        "tool_calls".to_string()
    } else {
        state.stop_reason.clone()
    }
}

pub(super) fn finalize_output(output: &mut AssistantMessage, state: &StreamState) {
    // If the model produced real content, keep the reasoning text as its own
    // Thinking block (matches the Anthropic/Google shape) instead of
    // discarding it. Only fall back to using it as the answer text itself
    // when there was no real content at all (pure-reasoning streams would
    // otherwise be a blank reply).
    let has_tool_calls = !state.tool_calls.is_empty();
    if (!state.text.is_empty() || has_tool_calls) && !state.reasoning.is_empty() {
        output.content.push(MessageContent::Thinking {
            thinking: state.reasoning.clone(),
            thinking_signature: None,
            redacted: false,
        });
    }
    let final_text = if !state.text.is_empty() {
        state.text.clone()
    } else if !state.reasoning.is_empty() && !has_tool_calls {
        // Only when there is nothing else: with tool calls, the reasoning
        // was thinking, and showing it as the answer leaks the chain of thought.
        state.reasoning.clone()
    } else {
        String::new()
    };
    // Some weaker-tool-calling models (seen via NVIDIA NIM's DeepSeek hosts)
    // narrate a tool call in plain text instead of only emitting a real
    // tool_calls delta — strip the leaked JSON so it never reaches the UI.
    let final_text = strip_leaked_tool_call_json(&final_text);
    if !final_text.is_empty() {
        output.content.push(MessageContent::Text { text: final_text });
    }

    let mut indices: Vec<u32> = state.tool_calls.keys().copied().collect();
    indices.sort_unstable();
    for idx in indices {
        if let Some(tc) = state.tool_calls.get(&idx) {
            let mut tc = tc.clone();
            // Some compatible servers never send a call id; the result has
            // to be matched back to its call by something.
            if tc.id.is_empty() {
                tc.id = format!("call_{idx}");
            }
            output.content.push(MessageContent::ToolCall(tc));
        }
    }
}

/// Parse the affordable-token count out of OpenRouter's low-credit 402 body,
/// e.g. "You requested up to 4096 tokens, but can only afford 38." → `Some(38)`.
/// Plain substring search rather than a regex — the phrase is a fixed OpenRouter
/// error format, not something that needs pattern flexibility.
pub(super) fn parse_openrouter_affordable_tokens(body: &str) -> Option<u32> {
    let marker = "can only afford ";
    let idx = body.find(marker)?;
    let rest = &body[idx + marker.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u32>().ok()
}

/// Extract the `detail` field from an RFC 7807 Problem Details body when it
/// describes a named-Function backend failure (`"Function id 'X': ..."`),
/// e.g. the account-not-found 404 and the degraded-function 400 seen from
/// custom OpenAI-compatible proxies. Returns `None` for the standard
/// `{"error":{"message":...}}` shape or anything else that doesn't mention
/// a Function, so it never misfires on ordinary provider errors.
pub(super) fn parse_function_state_error(body: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    let detail = json.get("detail")?.as_str()?;
    if !detail.contains("Function") {
        return None;
    }
    Some(detail.to_string())
}

pub(super) fn make_error_message(model: &str, provider: &str, api: &str, msg: &str) -> AssistantMessage {
    AssistantMessage {
        role: "assistant".to_string(),
        content: Vec::new(),
        api: api.to_string(),
        provider: provider.to_string(),
        model: model.to_string(),
        usage: Usage::default(),
        stop_reason: "error".to_string(),
        error_message: Some(msg.to_string()),
        timestamp: now_millis(),
        diagnostics: None,
    }
}
