//! Part of `turn.rs`.

use super::{AcpEvent, CostBreakdown, Diff, PromptPart, Usage, Value, json};

// ── Reading the agent's updates ─────────────────────────────────────────────

/// The agent's plan as a checklist.
pub(super) fn plan_text(entries: &[Value]) -> String {
    entries
        .iter()
        .map(|e| {
            let mark = match e.get("status").and_then(Value::as_str) {
                Some("completed") => "x",
                Some("in_progress") => "~",
                _ => " ",
            };
            format!(
                "[{mark}] {}",
                e.get("content").and_then(Value::as_str).unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A change to the plan an agent keeps.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum PlanChange {
    Show { id: String, text: String },
    Remove { id: String },
}

/// `plan` (v1: the whole list every time), `plan_update` (v2: a list, a markdown text, or a file, under a plan
/// id) and `plan_removed`.
pub(super) fn plan_change(kind: &str, u: &Value) -> Option<PlanChange> {
    match kind {
        "plan" => Some(PlanChange::Show {
            id: "legacy".to_owned(),
            text: plan_text(
                u.get("entries")
                    .and_then(Value::as_array)
                    .map_or(&[][..], Vec::as_slice),
            ),
        }),
        "plan_update" => {
            let plan = u.get("plan")?;
            let id = plan.get("planId")?.as_str()?.trim();
            if id.is_empty() {
                return None;
            }
            let text = match plan.get("type")?.as_str()? {
                "items" => plan_text(plan.get("entries")?.as_array()?),
                "markdown" => plan.get("content")?.as_str()?.to_owned(),
                "file" => format!("Plan: {}", plan.get("uri")?.as_str()?),
                // A kind of plan this client has never heard of: nothing honest to draw.
                _ => return None,
            };
            Some(PlanChange::Show {
                id: id.to_owned(),
                text,
            })
        }
        "plan_removed" => {
            let id = u.get("planId")?.as_str()?.trim();
            (!id.is_empty()).then(|| PlanChange::Remove { id: id.to_owned() })
        }
        _ => None,
    }
}

/// The text of a content block, when it is text.
pub(super) fn block_text(block: Option<&Value>) -> Option<String> {
    let b = block?;
    (b.get("type").and_then(Value::as_str) == Some("text"))
        .then(|| b.get("text").and_then(Value::as_str).map(str::to_owned))
        .flatten()
}

pub(super) fn blocks_text(blocks: &[Value]) -> String {
    blocks
        .iter()
        .filter_map(|b| block_text(Some(b)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What a `notice` says, bounded, or `None` when it has no title to show: (title, description, severity).
pub(super) fn notice(u: &Value) -> Option<(String, Option<String>, String)> {
    let cut = |key: &str, max: usize| {
        u.get(key)
            .and_then(Value::as_str)
            .map(|s| s.trim().chars().take(max).collect::<String>())
            .filter(|s| !s.is_empty())
    };
    let title = cut("title", 1024)?;
    Some((
        title,
        cut("description", 4096),
        cut("severity", 64).unwrap_or_else(|| "info".to_owned()),
    ))
}

/// Updates this client knows about but has nothing to draw for yet. Anything else is worth a trace line, once,
/// so a new protocol feature is not silently dropped.
pub(super) fn known_update(kind: &str) -> bool {
    matches!(
        kind,
        "user_message_chunk"
            | "user_message"
            | "agent_message"
            | "agent_thought"
            | "tool_call_content_chunk"
            | "terminal_update"
            | "terminal_output_chunk"
    )
}

/// A tool call being built up from `tool_call` and `tool_call_update` messages.
pub(super) struct Call {
    pub(super) name: &'static str,
    pub(super) args: Value,
    pub(super) started: bool,
    /// The agent's own word for what it is (`read`, `edit`, `execute`...), kept because a permission request for
    /// the call may leave it out.
    pub(super) kind: String,
    /// The agent gave the tool's name when it announced the call, so nothing later says which tool it is.
    pub(super) named: bool,
    /// Which of Vivianne's own tools it is, if it is one.
    pub(super) own: Option<String>,
    /// What the agent last called it and where it said it was, kept for the updates that don't say again.
    pub(super) title: Option<String>,
    pub(super) path: Option<String>,
    /// The change it said it was making: the update that ends a call may not say it again.
    pub(super) diff: Option<(String, Diff)>,
}

impl Call {
    pub(super) fn opening(&mut self, id: &str) -> AcpEvent {
        self.started = true;
        AcpEvent::ToolStart {
            id: id.to_owned(),
            name: self.name.to_owned(),
            args: self.args.clone(),
        }
    }
}

pub(super) fn text_chunk(update: &Value) -> Option<String> {
    update
        .pointer("/content/text")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// A v2 turn is over when the agent has taken the prompt (or the user has stopped it), nothing is waiting on
/// the user, and the session says it is idle.
/// A subagent's own session reports its work state too; only this turn's session says when the turn ends.
pub(super) fn another_sessions_state(params: &Value, session: &str) -> bool {
    params["update"]["sessionUpdate"] == "state_update"
        && params["sessionId"].as_str().is_some_and(|id| id != session)
}

pub(super) fn turn_settled(work: Option<&str>, begun: bool, waiting: usize) -> bool {
    begun && waiting == 0 && work == Some("idle")
}

pub(super) fn prompt_json(parts: &[PromptPart], images_ok: bool, who: &str) -> Vec<Value> {
    parts
        .iter()
        .map(|part| match part {
            PromptPart::Text(text) => json!({ "type": "text", "text": text }),
            PromptPart::Image { .. } if !images_ok => json!({ "type": "text", "text": format!("(The user attached an image, which {who} can't read.)") }),
            PromptPart::Image { base64, mime } => json!({ "type": "image", "data": base64, "mimeType": mime }),
        })
        .collect()
}

/// The API id of the model that did most of the work, from the per-model counts both adapters add to the idle
/// state.
pub(super) fn busiest_model(state: &Value) -> Option<String> {
    state
        .pointer("/_meta/quota/model_usage")?
        .as_array()?
        .iter()
        .max_by_key(|m| {
            m.pointer("/token_count/totalTokens")
                .and_then(Value::as_u64)
        })?
        .get("model")?
        .as_str()
        .map(|m| m.replace('/', "-").chars().take(80).collect())
}

/// A turn's tokens from the answer to `session/prompt`, and its cost when the agent reported one. `None` when
/// it reported neither.
pub(super) fn turn_usage(answer: &Value, cost: Option<f64>) -> Option<Usage> {
    let tokens = answer.get("usage");
    if tokens.is_none() && cost.is_none() {
        return None;
    }
    let n = |key: &str| {
        tokens
            .and_then(|u| u.get(key))
            .and_then(Value::as_u64)
            .map_or(0, |v| u32::try_from(v).unwrap_or(u32::MAX))
    };
    let (input, output, total) = (n("inputTokens"), n("outputTokens"), n("totalTokens"));
    Some(Usage {
        input,
        output,
        cache_read: n("cachedReadTokens"),
        cache_write: n("cachedWriteTokens"),
        total_tokens: if total > 0 { total } else { input + output },
        cost: cost.map(|total| CostBreakdown {
            total,
            ..CostBreakdown::default()
        }),
    })
}
