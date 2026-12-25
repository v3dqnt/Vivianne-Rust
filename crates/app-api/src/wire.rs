//! The wire format: JSON-RPC 2.0, one message per WebSocket text frame.
//!
//! A micro-app sends requests; Vivianne answers each one and pushes `session.event` notifications for the runs the app
//! started. Unknown methods get an error, unknown fields are ignored (R5.3).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Capability, Manifest};

/// A request from a micro-app. A message with no `id` is a notification and gets no answer.
#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

/// Error codes. The JSON-RPC ones keep their standard numbers; Vivianne's own sit in -32000..-32099.
pub mod code {
    pub const PARSE: i64 = -32700;
    pub const METHOD: i64 = -32601;
    pub const PARAMS: i64 = -32602;
    /// `hello` has not succeeded on this connection yet, or the token is wrong.
    pub const UNAUTHORIZED: i64 = -32001;
    /// The app is waiting for the person to approve it.
    pub const PENDING: i64 = -32002;
    /// The app was not granted the capability this call needs.
    pub const FORBIDDEN: i64 = -32003;
    /// The person switched the app off.
    pub const DISABLED: i64 = -32004;
    /// The app speaks another version of this API.
    pub const VERSION: i64 = -32005;
    /// The workspace is not one the person gave this app.
    pub const WORKSPACE: i64 = -32006;
    /// The session is already running, or is not this app's.
    pub const SESSION: i64 = -32007;
    /// The run could not start (no provider key, a busy thread, ...).
    pub const RUN: i64 = -32008;
    /// The app's daily token allowance is spent.
    pub const LIMIT: i64 = -32009;
    /// An app tool failed, timed out, or its app is gone.
    pub const TOOL: i64 = -32010;
}

#[must_use]
pub fn ok(id: &Value, result: &Value) -> String {
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

#[must_use]
pub fn err(id: &Value, code: i64, message: &str) -> String {
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
        .to_string()
}

#[must_use]
pub fn notify(method: &str, params: &Value) -> String {
    serde_json::json!({ "jsonrpc": "2.0", "method": method, "params": params }).to_string()
}

/// `hello`: the first call on every connection.
#[derive(Debug, Clone, Deserialize)]
pub struct Hello {
    pub api_version: u32,
    pub manifest: Manifest,
    /// The token Vivianne gave this app the first time it connected. Absent on that first time.
    #[serde(default)]
    pub token: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Waiting for the person.
    Pending,
    Approved,
    /// Switched off by the person (the kill switch).
    Disabled,
}

#[derive(Debug, Clone, Serialize)]
pub struct HelloResult {
    pub api_version: u32,
    pub status: Status,
    /// Only on the first connection: keep it and send it in every later `hello`. Vivianne keeps only its hash.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    pub granted: Vec<Capability>,
    /// Declared but not (yet) granted. Granting them is the person's call, never automatic (R4.3).
    pub not_granted: Vec<Capability>,
    /// The folders the person lets this app's sessions work in.
    pub projects: Vec<String>,
    /// Show this to the person: they approve with `viv apps approve <id> --code <it>`. It is the first 8 hex digits,
    /// upper case, of the SHA-256 of this app's token.
    pub pairing_code: String,
}

/// `session.start`: a new conversation, or another turn in one this app started earlier.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionStart {
    pub workspace: String,
    pub provider: String,
    pub model: String,
    pub prompt: String,
    /// Continue this conversation instead of starting one. It must be one this app started.
    #[serde(default)]
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SessionRef {
    pub session_id: String,
}

/// What a run reports, pushed as `session.event` with `{ "session_id", "event" }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEvent {
    Text {
        text: String,
    },
    ToolStart {
        name: String,
        summary: String,
    },
    ToolEnd {
        name: String,
        is_error: bool,
    },
    /// A tool needed the person's approval. Micro-app sessions cannot route that question to the person yet, so it
    /// was refused (R4.2: fail closed). The app never answers approvals itself.
    /// What one model call of the run used; counted against the app's daily tokens, and the run stops when they
    /// are spent.
    Usage {
        input: u64,
        output: u64,
    },
    ApprovalRefused {
        title: String,
    },
    /// A tool needs the person's approval and the question was put to them (`viv apps approvals`); the run waits.
    ApprovalAsked {
        title: String,
    },
    Done,
    Stopped,
    Failed {
        message: String,
    },
}

impl SessionEvent {
    #[must_use]
    pub fn is_last(&self) -> bool {
        matches!(self, Self::Done | Self::Stopped | Self::Failed { .. })
    }
}

/// `model.complete`: one answer from a model, on this machine's keys, with no tools.
#[derive(Debug, Clone, Deserialize)]
pub struct Complete {
    pub provider: String,
    pub model: String,
    #[serde(default)]
    pub system: Option<String>,
    pub messages: Vec<ChatLine>,
    /// At most this many output tokens (counted roughly); the answer is cut there. Capped at [`MAX_OUTPUT_TOKENS`].
    #[serde(default)]
    pub max_tokens: Option<u64>,
}

pub const MAX_OUTPUT_TOKENS: u64 = 8_192;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    User,
    Assistant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatLine {
    pub role: Speaker,
    pub text: String,
}

/// The answer to `model.complete`. Text pieces arrive first as `model.delta` notifications.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Completion {
    pub text: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// Cut at `max_tokens`.
    #[serde(default)]
    pub cut: bool,
}

/// `memory.write`: a note the project's agent can recall, marked as the app's.
#[derive(Debug, Clone, Deserialize)]
pub struct MemoryWrite {
    pub workspace: String,
    pub text: String,
}

pub const MAX_MEMORY_CHARS: usize = 2_000;

/// `memory.search`: the project's memories that match some words.
#[derive(Debug, Clone, Deserialize)]
pub struct MemorySearch {
    pub workspace: String,
    pub query: String,
    #[serde(default)]
    pub limit: Option<usize>,
}

/// A tool an app offers the person's agent (`tools.register`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolDecl {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "empty_schema")]
    pub input_schema: Value,
}

fn empty_schema() -> Value {
    serde_json::json!({ "type": "object" })
}

#[derive(Debug, Clone, Deserialize)]
pub struct ToolsRegister {
    pub tools: Vec<ToolDecl>,
}

/// `host.hello`: an agent's bridge (`viv apps mcp`), with the token in `apps/host.token`.
#[derive(Debug, Clone, Deserialize)]
pub struct HostHello {
    pub token: String,
}

/// `tools.call` from a host: `name` is `<app id>__<tool>`.
#[derive(Debug, Clone, Deserialize)]
pub struct ToolCall {
    pub name: String,
    #[serde(default)]
    pub arguments: Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_tagged_snake_case() {
        let e = serde_json::to_value(SessionEvent::ToolEnd {
            name: "read".into(),
            is_error: false,
        })
        .unwrap();
        assert_eq!(e["type"], "tool_end");
        assert!(SessionEvent::Stopped.is_last());
        assert!(
            !SessionEvent::Text {
                text: String::new()
            }
            .is_last()
        );
    }

    #[test]
    fn a_request_without_params_or_id_parses() {
        let r: Request = serde_json::from_str(r#"{"jsonrpc":"2.0","method":"ping"}"#).unwrap();
        assert!(r.id.is_none());
        assert!(r.params.is_null());
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let h: Hello = serde_json::from_str(
            r#"{"api_version":1,"future":true,"manifest":{"id":"notes","name":"Notes","version":"1.0","capabilities":["agent_sessions"],"extra":1}}"#,
        )
        .unwrap();
        assert_eq!(h.manifest.capabilities, vec![Capability::AgentSessions]);
    }
}
