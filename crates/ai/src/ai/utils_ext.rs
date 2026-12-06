use crate::ai::types::{AssistantMessage, Context, Usage};

// ============================================================================
// overflow.rs — context window overflow detection
// ============================================================================

use regex::Regex;
use std::sync::OnceLock;

fn overflow_patterns() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        vec![
            Regex::new(r"(?i)prompt is too long").unwrap(),
            Regex::new(r"(?i)request_too_large").unwrap(),
            Regex::new(r"(?i)input is too long for requested model").unwrap(),
            Regex::new(r"(?i)exceeds the context window").unwrap(),
            Regex::new(r"(?i)exceeds (?:the )?(?:model'?s )?maximum context length(?: of [\d,]+ tokens?|\s*\([\d,]+\))").unwrap(),
            Regex::new(r"(?i)input token count.*exceeds the maximum").unwrap(),
            Regex::new(r"(?i)maximum prompt length is \d+").unwrap(),
            Regex::new(r"(?i)reduce the length of the messages").unwrap(),
            Regex::new(r"(?i)maximum context length is \d+ tokens").unwrap(),
            Regex::new(r"(?i)exceeds (?:the )?maximum allowed input length of [\d,]+ tokens?").unwrap(),
            Regex::new(r"(?i)input \(\d+ tokens\) is longer than the model'?s context length \(\d+ tokens\)").unwrap(),
            Regex::new(r"(?i)exceeds the limit of \d+").unwrap(),
            Regex::new(r"(?i)exceeds the available context size").unwrap(),
            Regex::new(r"(?i)greater than the context length").unwrap(),
            Regex::new(r"(?i)context window exceeds limit").unwrap(),
            Regex::new(r"(?i)exceeded model token limit").unwrap(),
            Regex::new(r"(?i)too large for model with \d+ maximum context length").unwrap(),
            Regex::new(r"(?i)model_context_window_exceeded").unwrap(),
            Regex::new(r"(?i)prompt too long; exceeded (?:max )?context length").unwrap(),
            Regex::new(r"(?i)context[_ ]length[_ ]exceeded").unwrap(),
            Regex::new(r"(?i)too many tokens").unwrap(),
            Regex::new(r"(?i)token limit exceeded").unwrap(),
            Regex::new(r"(?i)^4(?:00|13)\s*(?:status code)?\s*\(no body\)").unwrap(),
        ]
    })
}

fn non_overflow_patterns() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        vec![
            Regex::new(r"(?i)^(Throttling error|Service unavailable):").unwrap(),
            Regex::new(r"(?i)rate limit").unwrap(),
            Regex::new(r"(?i)too many requests").unwrap(),
        ]
    })
}

pub fn is_context_overflow(message: &AssistantMessage, context_window: Option<u32>) -> bool {
    // Case 1: error message pattern matching
    if message.stop_reason == "error" {
        if let Some(ref err_msg) = message.error_message {
            let is_non_overflow = non_overflow_patterns().iter().any(|p| p.is_match(err_msg.as_str()));
            if !is_non_overflow && overflow_patterns().iter().any(|p| p.is_match(err_msg.as_str())) {
                return true;
            }
        }
    }

    // Case 2: silent overflow (z.ai style) — usage.input > context_window
    if let Some(cw) = context_window {
        if message.stop_reason == "stop" {
            let input_tokens = message.usage.input + message.usage.cache_read;
            if input_tokens > cw {
                return true;
            }
        }

        // Case 3: Xiaomi MiMo style — length stop with zero output filling the window
        if message.stop_reason == "length" && message.usage.output == 0 {
            let input_tokens = message.usage.input + message.usage.cache_read;
            if input_tokens as f64 >= cw as f64 * 0.99 {
                return true;
            }
        }
    }

    false
}

// ============================================================================
// estimate.rs — token count estimation
// ============================================================================

const CHARS_PER_TOKEN: usize = 4;

#[derive(Debug, Clone)]
pub struct ContextUsageEstimate {
    /// Estimated total context tokens
    pub tokens: u32,
    /// Tokens reported by the most recent assistant usage block
    pub usage_tokens: u32,
    /// Estimated tokens after the most recent assistant usage block
    pub trailing_tokens: u32,
    /// Index of the message providing usage, or None
    pub last_usage_index: Option<usize>,
}
pub fn calculate_context_tokens(usage: &Usage) -> u32 {
    if usage.total_tokens > 0 {
        usage.total_tokens
    } else {
        usage.input + usage.output + usage.cache_read + usage.cache_write
    }
}

pub fn estimate_text_tokens(text: &str) -> u32 {
    text.len().div_ceil(CHARS_PER_TOKEN) as u32
}

pub fn estimate_context_tokens(context: &Context) -> ContextUsageEstimate {
    let messages = &context.messages;

    // Find last assistant message with valid usage
    let usage_info = messages.iter().enumerate().rev().find_map(|(i, msg)| {
        if msg.role != "assistant" { return None; }
        if msg.stop_reason.as_deref() == Some("aborted") || msg.stop_reason.as_deref() == Some("error") {
            return None;
        }
        let tokens = calculate_context_tokens(&msg.usage.clone().unwrap_or_default());
        if tokens > 0 { Some((tokens, i)) } else { None }
    });

    if let Some((usage_tokens, idx)) = usage_info {
        let trailing_tokens: u32 = messages[idx + 1..].iter().map(|m| {
            estimate_text_tokens(&m.content_text())
        }).sum();
        return ContextUsageEstimate {
            tokens: usage_tokens + trailing_tokens,
            usage_tokens,
            trailing_tokens,
            last_usage_index: Some(idx),
        };
    }

    // No usage info: estimate everything
    let mut prefix_tokens = 0u32;
    if let Some(ref sp) = context.system_prompt {
        prefix_tokens += estimate_text_tokens(sp.as_str());
    }

    let msg_tokens: u32 = messages.iter().map(|m| estimate_text_tokens(&m.content_text())).sum();
    let total = msg_tokens + prefix_tokens;

    ContextUsageEstimate {
        tokens: total,
        usage_tokens: 0,
        trailing_tokens: total,
        last_usage_index: None,
    }
}

// ============================================================================
// provider_env.rs — env var resolution with scoped overrides
// ============================================================================

use crate::ai::auth::ProviderEnv;

/// Resolve a provider env value from scoped overrides or process environment.
pub fn get_provider_env_value(name: &str, env: Option<&ProviderEnv>) -> Option<String> {
    if let Some(map) = env {
        if let Some(val) = map.get(name) {
            return Some(val.clone());
        }
    }
    std::env::var(name).ok()
}
