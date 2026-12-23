//! A training record: one finished session as chat messages with tool calls, the way training sets for tool-using
//! models are written, and beside it, labelled as inferred, a reconstruction of how the work went. A person who wants
//! only the messages ignores the reconstruction.
//!
//! Left out of the messages: what the app added (instructions, the clock, memory), web and desktop content (strangers'
//! text and whatever was on a screen), the stub of an archived thread. Everything that stays goes through the scrubber.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use vivianne_core::{Message, Role};

use super::scrub::{Found, scrub};
use crate::store::SavedThread;

/// A tool result or argument longer than this is cut.
const CUT: usize = 1500;
/// The fewest and most messages a session must have to be worth a record.
const FEWEST: usize = 2;
const MOST: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Msg {
    pub role: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<Call>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

/// How the work went, as a model worked it out from the messages. Optional to train on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Inferred {
    pub goal: String,
    pub approach: Vec<String>,
    pub pitfalls: Vec<String>,
    pub outcome: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub v: u8,
    /// A hash of the thread's id, so the same session is one record and nothing names it.
    pub id: String,
    pub messages: Vec<Msg>,
    pub tool_calls: u32,
    pub tool_failures: u32,
    /// Always `inferred`: the text below was written by a model, not recorded.
    pub inferred_label: String,
    pub inferred: Option<Inferred>,
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let mut out: String = text.chars().take(max).collect();
        out.push_str(" [cut]");
        out
    }
}

/// A hash of the session as it stands now: changes when a message is added or changed.
#[must_use]
pub fn fingerprint(thread: &SavedThread) -> String {
    let mut hash = Sha256::new();
    hash.update(thread.history.len().to_le_bytes());
    for m in &thread.history {
        hash.update(m.text.as_bytes());
        hash.update([0]);
    }
    hex(&hash.finalize()[..12])
}

#[allow(clippy::format_collect)]
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A record of the session, or why there is none: too short or too long, never answered, or mostly failures.
///
/// # Errors
/// Why the session is not worth a record.
pub fn build(thread: &SavedThread) -> Result<(Record, Found), String> {
    if crate::dormant::is_shrunk(thread) {
        return Err("it was archived, and only its summary is left".to_owned());
    }
    let history: Vec<&Message> = thread
        .history
        .iter()
        .filter(|m| m.context.is_none())
        .collect();
    if history.len() < FEWEST || history.len() > MOST {
        return Err("too short or too long".to_owned());
    }
    let answered = history
        .iter()
        .rev()
        .find(|m| m.role == Role::Assistant)
        .is_some_and(|m| !m.text.trim().is_empty() && m.tool_calls.is_empty());
    if !answered {
        return Err("the session never reached an answer".to_owned());
    }
    let mut names: BTreeMap<&str, &str> = BTreeMap::new();
    for m in &history {
        for call in &m.tool_calls {
            names.insert(call.id.as_str(), call.name.as_str());
        }
    }
    let (mut calls, mut failures, mut found) = (0_u32, 0_u32, 0);
    let mut messages = Vec::new();
    for m in history {
        let clean = |text: &str, found: &mut Found| {
            let (t, n) = scrub(&cut(text, CUT * 4), &thread.workspace);
            *found += n;
            t
        };
        match m.role {
            Role::User | Role::System => messages.push(Msg {
                role: "user".to_owned(),
                content: clean(&m.text, &mut found),
                tool_calls: Vec::new(),
                tool_call_id: None,
            }),
            Role::Assistant => {
                calls += u32::try_from(m.tool_calls.len()).unwrap_or(u32::MAX);
                let tool_calls = m
                    .tool_calls
                    .iter()
                    .map(|c| Call {
                        name: c.name.clone(),
                        arguments: clean(&cut(&c.args.to_string(), CUT), &mut found),
                    })
                    .collect();
                messages.push(Msg {
                    role: "assistant".to_owned(),
                    content: clean(&m.text, &mut found),
                    tool_calls,
                    tool_call_id: None,
                });
            }
            Role::Tool => {
                let name = m
                    .tool_call_id
                    .as_deref()
                    .and_then(|id| names.get(id))
                    .copied()
                    .unwrap_or("");
                if m.failed() {
                    failures += 1;
                }
                let content = if vivianne_core::returns_desktop_content(name) {
                    "[omitted: web or desktop content]".to_owned()
                } else {
                    clean(&cut(&m.text, CUT), &mut found)
                };
                messages.push(Msg {
                    role: "tool".to_owned(),
                    content,
                    tool_calls: Vec::new(),
                    tool_call_id: m.tool_call_id.clone(),
                });
            }
        }
    }
    if calls > 0 && failures * 2 > calls {
        return Err("most of its tool calls failed".to_owned());
    }
    let id = hex(&Sha256::digest(thread.id.as_bytes())[..8]);
    Ok((
        Record {
            v: 1,
            id,
            messages,
            tool_calls: calls,
            tool_failures: failures,
            inferred_label: "inferred".to_owned(),
            inferred: None,
        },
        found,
    ))
}

/// What the model that reconstructs the work is told.
pub const RECONSTRUCT_PROMPT: &str = "You read a finished session between a person and a coding agent, with personal details \
already replaced by placeholders such as <email>. Work out how the work went, from what the messages show and no further. \
Reply with one JSON object and nothing else: {\"goal\": \"what the person wanted, one sentence\", \"approach\": [\"the \
steps the agent took, in order, each one sentence\"], \"pitfalls\": [\"what went wrong or was tried and dropped, and why\"], \
\"outcome\": \"completed\" | \"partial\" | \"failed\"}. At most ten steps and five pitfalls. Never write a name, an address, \
a key or a number that identifies anyone; keep the placeholders as they are.";

/// The session as the model that reconstructs it is shown it, within `max` characters.
#[must_use]
#[allow(clippy::format_collect, clippy::format_push_string)]
pub fn transcript(record: &Record, max: usize) -> String {
    let mut out = String::new();
    for m in &record.messages {
        let calls: String = m
            .tool_calls
            .iter()
            .map(|c| format!(" [{}]", c.name))
            .collect();
        out.push_str(&format!("{}{calls}: {}\n", m.role, cut(&m.content, 600)));
        if out.chars().count() > max {
            break;
        }
    }
    out.chars().take(max).collect()
}

/// Puts the model's reply into the record, scrubbed again and cut to size.
///
/// # Errors
/// The reply is not what was asked for.
pub fn attach(record: &mut Record, reply: &str, project: &str) -> Result<(), String> {
    let text = reply.trim();
    let text = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .unwrap_or(text);
    let text = text.strip_suffix("```").unwrap_or(text).trim();
    let mut inferred: Inferred = serde_json::from_str(text)
        .map_err(|e| format!("the reconstruction is not what was asked: {e}"))?;
    if !matches!(
        inferred.outcome.as_str(),
        "completed" | "partial" | "failed"
    ) {
        return Err("the outcome is none of the three".to_owned());
    }
    let tidy = |s: &str| scrub(&cut(s.trim(), 300), project).0;
    inferred.goal = tidy(&inferred.goal);
    inferred.approach = inferred.approach.iter().take(10).map(|s| tidy(s)).collect();
    inferred.pitfalls = inferred.pitfalls.iter().take(5).map(|s| tidy(s)).collect();
    record.inferred = Some(inferred);
    Ok(())
}

/// Whether anything personal or secret is still in the record, anywhere in it.
#[must_use]
pub fn leaks(record: &Record, project: &str) -> bool {
    serde_json::to_string(record).is_ok_and(|text| super::scrub::leaks(&text, project))
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
