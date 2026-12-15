//! One turn with an agent: send the user's message, turn what the agent streams back into [`AcpEvent`]s, and
//! end the turn the way the protocol says it ends.
//!
//! A v1 turn ends on the answer to `session/prompt`. A v2 turn ends when the agent has taken the prompt, nothing
//! is waiting on the user, and the session says it is idle: the answer only says the prompt was inserted, and the
//! work it started goes on after it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc::{self, UnboundedSender};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use vivianne_ai::ai::types::{CostBreakdown, Usage};

use super::conn::{Conn, Incoming, RpcError, kill_tree, trace};
use super::diffs::{Diff, tool_content};
use super::info::{apply_session_info, remember_context};
use super::limits;
use super::permission::{
    Disposition, call_id, cancelled_outcome, disposition, options_of, permission_ask,
    permission_outcome, tool_name,
};
use super::registry::Harness;
use super::session::{
    DELEGATE, Line, digest, forget_session, looks_unauthenticated, needs_sign_in, save_session,
    session_key,
};
use super::stderr;
use crate::Spent;

mod reading;
use reading::{
    Call, PlanChange, another_sessions_state, block_text, blocks_text, busiest_model, known_update,
    notice, plan_change, prompt_json, text_chunk, turn_settled, turn_usage,
};
mod control;
use control::{EndOwnTools, PromptGuard, answer_permission, build_prompt, stop_turn};
mod run;
pub(crate) use run::*;

/// How long `session/close` gets to answer after a session-wide Stop.
const STOP_CLOSE_TIMEOUT: Duration = Duration::from_secs(10);
/// How often a turn rechecks whether it has settled (a dialog that closed after the session went idle).
const SETTLE_CHECK: Duration = Duration::from_millis(100);

/// What the agent is doing, as the chat can draw it. The agent runs its own tools, so tool calls here are
/// things that happen, not things to run.
#[derive(Debug)]
pub enum AcpEvent {
    Text(String),
    Thought(String),
    ToolStart {
        id: String,
        name: String,
        args: Value,
    },
    ToolEnd {
        id: String,
        name: String,
        args: Value,
        output: String,
        is_error: bool,
    },
    /// The agent's plan, as a checklist (`[x]` done, `[~]` doing, `[ ]` to do). Empty when the plan was removed.
    Plan(String),
    /// Something the agent wants the user to see that is not part of the work.
    Notice {
        title: String,
        text: String,
        is_error: bool,
    },
    /// The agent wants to do something and asks first. It waits until this is answered.
    Permission(PermissionRequest),
    /// What the turn used, sent once as it ends, when the agent said. Whoever knows the thread records it.
    Usage(Spent),
}

/// A tool call as it is shown when asking.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolInfo {
    pub id: String,
    pub name: String,
    pub args: Value,
}

#[derive(Debug)]
pub struct PermissionRequest {
    pub tool: ToolInfo,
    /// What to tell the user, for example "Claude Code wants to: run the tests".
    pub why: Option<String>,
    reply: oneshot::Sender<bool>,
}

impl PermissionRequest {
    /// Answers the agent. Dropping the request without answering refuses.
    pub fn answer(self, allow: bool) {
        let _ = self.reply.send(allow);
    }
}

/// How a turn ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Finished,
    /// The user stopped it.
    Stopped,
    /// It did not finish, and why.
    Failed(String),
}

/// A piece of what the user sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptPart {
    Text(String),
    Image { base64: String, mime: String },
}

/// What a turn needs to know.
#[derive(Debug)]
pub struct TurnRequest<'a> {
    /// The user's message.
    pub prompt: &'a [PromptPart],
    /// The conversation before this message, for an agent that wasn't there for it.
    pub earlier: &'a [Line],
    /// Plan mode: the agent may look but not change anything.
    pub plan_mode: bool,
    /// Bypass mode: every request is allowed without asking.
    pub bypass: bool,
    /// The user's MCP servers, handed to the agent when its session opens.
    pub mcp_servers: &'a [super::own_tools::McpServerSpec],
    /// Vivianne's own tools, offered to the agent for this turn.
    pub own: Option<super::own_tools::OwnTools>,
}

/// What a turn produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnEnd {
    pub outcome: Outcome,
    /// What the agent said, for the conversation's record.
    pub reply: String,
}

/// Turns the agent's updates into events, remembering what is in flight and what the agent said about its state.
struct Updates {
    who: String,
    thread: String,
    follows_work: bool,
    calls: HashMap<String, Call>,
    /// The session's work state (v2): `running`, `idle`, `requires_action`.
    work: Option<String>,
    idle_reason: Option<String>,
    idle_error: Option<Value>,
    /// The tokens of the work that ended (v2 says them there, not in the answer to `session/prompt`).
    idle_usage: Option<Value>,
    cost: Option<f64>,
    shown_plan: Option<String>,
    compactions: HashMap<String, String>,
    unknown: HashSet<String>,
    /// The agent's id, for what it says about the person's plan.
    harness: String,
    /// The model the usage belongs to by its API id, where the agent says (the Claude adapter does).
    model: Option<String>,
}

impl Updates {
    fn new(who: &str, thread: &str, follows_work: bool) -> Self {
        Self {
            who: who.to_owned(),
            thread: thread.to_owned(),
            follows_work,
            calls: HashMap::new(),
            work: None,
            idle_reason: None,
            idle_error: None,
            idle_usage: None,
            cost: None,
            shown_plan: None,
            compactions: HashMap::new(),
            unknown: HashSet::new(),
            harness: String::new(),
            model: None,
        }
    }

    /// The agent's word for the kind of a tool call it announced.
    fn kind_of(&self, id: &str) -> Option<String> {
        self.calls
            .get(id)
            .map(|c| c.kind.clone())
            .filter(|k| !k.is_empty())
    }

    /// Whether a question is about one of Vivianne's own tools that only looks, as offered to this agent: asking
    /// the user about those would be asking to let Vivianne read what it offered to be read.
    fn only_looks(&self, conn: &Conn, question: &Value) -> bool {
        call_id(question)
            .and_then(|id| self.calls.get(id))
            .and_then(|c| c.own.as_deref())
            .is_some_and(|name| {
                conn.mcp.is_offered(name)
                    && vivianne_core::Mode::Plan.allows(name)
                    && super::permission::agrees(question, name)
            })
    }

    fn apply(&mut self, conn: &Conn, update: &Value) -> Vec<AcpEvent> {
        let kind = update
            .get("sessionUpdate")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match kind {
            "agent_message_chunk" => text_chunk(update).map(AcpEvent::Text).into_iter().collect(),
            "agent_thought_chunk" => text_chunk(update)
                .map(AcpEvent::Thought)
                .into_iter()
                .collect(),
            "state_update" => {
                self.state(update);
                Vec::new()
            }
            "tool_call" | "tool_call_update" => self.tool(update),
            "plan" | "plan_update" | "plan_removed" => self.plan(kind, update),
            "compaction_update" | "compaction_summary_chunk" => self.compaction(kind, update),
            "notice" => notice(update)
                .map(|(title, description, severity)| AcpEvent::Notice {
                    text: description.unwrap_or_else(|| title.clone()),
                    title,
                    is_error: severity == "error",
                })
                .into_iter()
                .collect(),
            "available_commands_update"
            | "current_mode_update"
            | "config_option_update"
            | "session_info_update" => {
                apply_session_info(
                    &mut conn
                        .info
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner),
                    kind,
                    update,
                );
                Vec::new()
            }
            "usage_update" => {
                limits::note(&self.harness, update);
                if let Some(model) = update
                    .pointer("/_meta/_claude~1model")
                    .and_then(Value::as_str)
                {
                    self.model = Some(model.replace('/', "-").chars().take(80).collect());
                }
                if let (Some(used), Some(size)) = (
                    update.get("used").and_then(Value::as_u64),
                    update.get("size").and_then(Value::as_u64),
                ) {
                    remember_context(&self.thread, used, size);
                }
                if let Some(amount) = update.pointer("/cost/amount").and_then(Value::as_f64) {
                    self.cost = Some(amount);
                }
                Vec::new()
            }
            other => {
                if !known_update(other) && self.unknown.insert(other.to_owned()) {
                    trace(
                        &self.who,
                        format!("session update this client does not know: {other}"),
                    );
                }
                Vec::new()
            }
        }
    }

    /// A v2 session's work state. v1 has no such update.
    fn state(&mut self, u: &Value) {
        if !self.follows_work {
            return;
        }
        let Some(now) = u.get("state").and_then(Value::as_str) else {
            return;
        };
        if !matches!(now, "running" | "idle" | "requires_action")
            && self.work.as_deref() != Some(now)
        {
            // A state this client doesn't know is never read as idle: it may mean anything, including more work.
            trace(
                &self.who,
                format!("state update this client does not know: {now}"),
            );
        }
        self.work = Some(now.to_owned());
        if now == "idle" {
            // An idle may say why the work stopped, or say nothing: no reason is a turn that finished.
            self.idle_reason = Some(
                u.get("stopReason")
                    .and_then(Value::as_str)
                    .unwrap_or("end_turn")
                    .to_owned(),
            );
            self.idle_error = u.get("error").filter(|e| e.is_object()).cloned();
            if let Some(usage) = u.get("usage").filter(|v| v.is_object()) {
                self.idle_usage = Some(json!({ "usage": usage }));
            }
            if let Some(model) = busiest_model(u) {
                self.model.get_or_insert(model);
            }
        }
    }

    fn tool(&mut self, u: &Value) -> Vec<AcpEvent> {
        let Some(id) = u
            .get("toolCallId")
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            return Vec::new();
        };
        let call = self.calls.entry(id.clone()).or_insert_with(|| Call {
            name: "tool",
            args: json!({}),
            started: false,
            kind: String::new(),
            named: false,
            own: None,
            title: None,
            path: None,
            diff: None,
        });
        let names = u.get("name").is_some_and(Value::is_string);
        // An agent that names its tools is believed about the name only. Otherwise the latest arguments say what
        // the call is, and a call can turn into something else.
        if names || (!call.named && u.get("rawInput").is_some_and(Value::is_object)) {
            call.own = super::permission::own_tool(u).map(str::to_owned);
            call.named |= names;
        }
        if let Some(kind) = u.get("kind").and_then(Value::as_str) {
            call.name = tool_name(kind);
            kind.clone_into(&mut call.kind);
        }
        if let Some(raw) = u.get("rawInput").filter(|v| v.is_object()) {
            call.args = raw.clone();
        }
        if let Some(title) = u.get("title").and_then(Value::as_str) {
            call.title = Some(title.to_owned());
        }
        if let Some(path) = u.pointer("/locations/0/path").and_then(Value::as_str) {
            call.path = Some(path.to_owned());
        }
        let (listing, diff) = tool_content(u.get("content"));
        if let Some(diff) = diff {
            call.path.get_or_insert_with(|| diff.path.clone());
            call.diff = Some((listing, diff));
        }
        if let Some(args) = call.args.as_object_mut() {
            if let Some(title) = &call.title {
                args.entry("title").or_insert_with(|| json!(title));
                // What the chat's tool rows read: a command, a path.
                if call.name == "bash" {
                    args.entry("command").or_insert_with(|| json!(title));
                }
            }
            if let Some(path) = &call.path {
                args.entry("path").or_insert_with(|| json!(path));
            }
        }
        // A call announced with an empty input is still being written (Claude titles it "Terminal" or
        // "Preparing file"): its row waits for the update that says what it is.
        let blank = u["status"] == "pending"
            && u["rawInput"]
                .as_object()
                .is_some_and(serde_json::Map::is_empty);
        let mut events = Vec::new();
        if !call.started && !blank {
            events.push(call.opening(&id));
        }
        let status = u.get("status").and_then(Value::as_str).unwrap_or_default();
        if status == "completed" || status == "failed" {
            events.push(self.finish(&id, u, status == "failed"));
        }
        events
    }

    /// The end of a tool call, with a diff drawn as an edit (before and after).
    fn finish(&mut self, id: &str, u: &Value, is_error: bool) -> AcpEvent {
        let call = self.calls.remove(id).unwrap_or(Call {
            name: "tool",
            args: json!({}),
            started: true,
            kind: String::new(),
            named: false,
            own: None,
            title: None,
            path: None,
            diff: None,
        });
        let (mut body, mut diff) = tool_content(u.get("content"));
        if let Some((listing, said)) = call.diff {
            // What it said it would change is not what happened if it failed.
            if body.is_empty() && !is_error {
                body = listing;
            }
            diff.get_or_insert(said);
        }
        let mut args = call.args;
        let name = if let Some(Diff { path, old, new }) = diff {
            if let Some(map) = args.as_object_mut() {
                map.insert("path".to_owned(), json!(path));
                map.insert("old_string".to_owned(), json!(old));
                map.insert("new_string".to_owned(), json!(new));
            }
            "edit"
        } else {
            call.name
        };
        let output = if body.is_empty() {
            u.get("rawOutput").map_or_else(
                || {
                    if is_error {
                        "Failed.".to_owned()
                    } else {
                        "Done.".to_owned()
                    }
                },
                ToString::to_string,
            )
        } else {
            body
        };
        AcpEvent::ToolEnd {
            id: id.to_owned(),
            name: name.to_owned(),
            args,
            output,
            is_error,
        }
    }

    fn plan(&mut self, kind: &str, u: &Value) -> Vec<AcpEvent> {
        let Some(change) = plan_change(kind, u) else {
            if self.unknown.insert(format!("{kind}:unreadable")) {
                trace(&self.who, format!("a {kind} this client can't read: {u}"));
            }
            return Vec::new();
        };
        match change {
            PlanChange::Show { id, text } => {
                self.shown_plan = Some(id);
                vec![AcpEvent::Plan(text)]
            }
            // Removing the plan on show empties the panel; removing one that was never the one on show changes nothing.
            PlanChange::Remove { id } if self.shown_plan.as_deref() == Some(id.as_str()) => {
                self.shown_plan = None;
                vec![AcpEvent::Plan(String::new())]
            }
            PlanChange::Remove { .. } => Vec::new(),
        }
    }

    /// The agent compacting its own context: one row, open while it runs.
    fn compaction(&mut self, kind: &str, u: &Value) -> Vec<AcpEvent> {
        let Some(compaction) = u.get("compactionId").and_then(Value::as_str) else {
            return Vec::new();
        };
        let id = format!("acp-compaction:{compaction}");
        let args = json!({ "title": "Compact context" });
        let mut events = Vec::new();
        if !self.compactions.contains_key(&id) {
            self.compactions.insert(id.clone(), String::new());
            events.push(AcpEvent::ToolStart {
                id: id.clone(),
                name: "compact_context".to_owned(),
                args: args.clone(),
            });
        }
        if kind == "compaction_summary_chunk" {
            if let (Some(text), Some(so_far)) =
                (block_text(u.get("content")), self.compactions.get_mut(&id))
            {
                so_far.push_str(&text);
            }
            return events;
        }
        let summary = u
            .get("summary")
            .and_then(Value::as_array)
            .map(|b| blocks_text(b))
            .unwrap_or_default();
        match u
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("in_progress")
        {
            done @ ("completed" | "failed" | "cancelled") => {
                let streamed = self.compactions.remove(&id).unwrap_or_default();
                let failed = done != "completed";
                let output = if failed {
                    u.get("error")
                        .and_then(Value::as_str)
                        .filter(|e| !e.is_empty())
                        .map_or_else(|| format!("Compaction {done}."), str::to_owned)
                } else if !summary.is_empty() {
                    summary
                } else if !streamed.is_empty() {
                    streamed
                } else {
                    "Done.".to_owned()
                };
                events.push(AcpEvent::ToolEnd {
                    id,
                    name: "compact_context".to_owned(),
                    args,
                    output,
                    is_error: failed,
                });
            }
            // Still going, or a state this client doesn't know: still going.
            _ => {
                if !summary.is_empty() {
                    self.compactions.insert(id, summary);
                }
            }
        }
        events
    }

    /// Ends the calls and compactions a stop or a failure left open.
    fn stop_open(&mut self) -> Vec<AcpEvent> {
        let mut events: Vec<AcpEvent> = self
            .compactions
            .drain()
            .map(|(id, _)| AcpEvent::ToolEnd {
                id,
                name: "compact_context".to_owned(),
                args: json!({ "title": "Compact context" }),
                output: "Stopped.".to_owned(),
                is_error: true,
            })
            .collect();
        for (id, mut call) in self.calls.drain() {
            // One still waiting for its input never drew a row: it did happen, so it gets one.
            if !call.started {
                events.push(call.opening(&id));
            }
            events.push(AcpEvent::ToolEnd {
                id,
                name: call.name.to_owned(),
                args: call.args,
                output: "Stopped.".to_owned(),
                is_error: true,
            });
        }
        events
    }
}

#[cfg(test)]
#[path = "turn_tests.rs"]
mod tests;
