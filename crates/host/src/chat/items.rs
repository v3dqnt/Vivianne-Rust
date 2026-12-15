//! What the transcript shows, and how agent events change it. Nothing is drawn here,
//! so all of this is unit tested.

use serde::Serialize;
use serde_json::Value;
use vivianne_runtime::AgentEvent;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolItem {
    pub id: String,
    pub name: String,
    pub args: Value,
    /// `None` while the tool is still running.
    pub output: Option<String>,
    pub is_error: bool,
    /// What the tool reported beyond its text (the original tools' `details`).
    pub details: Option<Value>,
}

/// An interface is sent the call together with what its row says and what is shown under it.
impl Serialize for ToolItem {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Sent<'a> {
            id: &'a str,
            name: &'a str,
            args: &'a Value,
            output: Option<&'a str>,
            is_error: bool,
            details: Option<&'a Value>,
            header: super::headers::Header,
            body: Option<super::bodies::Body>,
        }
        Sent {
            id: &self.id,
            name: &self.name,
            args: &self.args,
            output: self.output.as_deref(),
            is_error: self.is_error,
            details: self.details.as_ref(),
            header: super::headers::header_of(self),
            body: super::bodies::body_of(self),
        }
        .serialize(to)
    }
}

/// How serious a notice is. The transcript says it with an icon and a word, not with colour alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    /// Something went wrong and was not done.
    Error,
    /// Something to know, or something refused, that is not a failure.
    Warning,
    /// A plain marker in the thread.
    Info,
}

impl NoticeKind {
    /// The word that leads the notice; a plain note needs none.
    #[must_use]
    pub fn label(self) -> Option<&'static str> {
        match self {
            Self::Error => Some("Error"),
            Self::Warning => Some("Warning"),
            Self::Info => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Item {
    User(String),
    Assistant(String),
    /// The model's reasoning, shown while it works. Not saved with the conversation.
    Thought(String),
    Tool(ToolItem),
    /// A plain note: `NoticeKind::Info`.
    Notice(String),
    /// A notice that is a problem or a warning, with its severity.
    Alert(NoticeKind, String),
    /// A coding agent asks to do something. `answer` is `None` until the user decides.
    Approval {
        id: String,
        title: String,
        answer: Option<bool>,
    },
    /// The agent asks the person questions. `answer` is `None` until they answer.
    Question {
        id: String,
        questions: Vec<vivianne_interaction::Question>,
        answer: Option<vivianne_interaction::Answer>,
    },
}

/// The transcript of a saved conversation: what was said, and each tool call with what it answered. The
/// condensed-history checkpoint is not something anyone said, so it is left out.
#[must_use]
pub fn from_history(history: &[vivianne_core::Message]) -> Vec<Item> {
    use vivianne_core::Role;
    let mut items = Vec::new();
    for (at, message) in history.iter().enumerate() {
        match message.role {
            // What memory had on a request is shown as the row it was fetched in.
            Role::User
                if message.context == Some(vivianne_core::context::ContextSource::Memory) =>
            {
                items.push(Item::Tool(ToolItem {
                    id: format!("{MEMORY}{at}"),
                    name: MEMORY_ROW.to_owned(),
                    args: serde_json::json!({}),
                    output: Some(message.text.clone()),
                    is_error: false,
                    details: None,
                }));
            }
            // Instruction files, the clock and the like are for the model, not the transcript.
            Role::User if message.context.is_some() => {}
            Role::User if message.text.trim_start().starts_with("<compacted_history>") => {}
            Role::User => items.push(Item::User(message.text.clone())),
            Role::Assistant => {
                if !message.text.trim().is_empty() {
                    items.push(Item::Assistant(message.text.clone()));
                }
                for call in &message.tool_calls {
                    // A question the app closed on, still open: it is asked again, under an id of its own.
                    if let Some(questions) = open_question(history, message, call) {
                        items.push(Item::Question {
                            id: format!("{LATE}{}", call.id),
                            questions,
                            answer: None,
                        });
                        continue;
                    }
                    let answer = history.iter().find(|m| {
                        m.role == Role::Tool && m.tool_call_id.as_deref() == Some(&call.id)
                    });
                    // A call nobody answered was cut off (the run was stopped, or the app closed): nothing is running
                    // for it now, so the row says so instead of working for ever.
                    items.push(Item::Tool(ToolItem {
                        id: call.id.clone(),
                        name: call.name.clone(),
                        args: call.args.clone(),
                        is_error: answer.is_none_or(vivianne_core::Message::failed),
                        output: Some(answer.map_or_else(|| CUT_OFF.to_owned(), |a| a.text.clone())),
                        details: None,
                    }));
                }
            }
            Role::Tool | Role::System => {}
        }
    }
    items
}

/// What a tool row says when its run ended before it did.
pub const CUT_OFF: &str = "Stopped before it finished.";

/// Ends every tool row still waiting for its result, for when the run is over: nothing can answer them now.
/// The indexes of the rows that changed.
pub fn settle(items: &mut [Item]) -> Vec<usize> {
    let mut changed = Vec::new();
    for (index, item) in items.iter_mut().enumerate() {
        if let Item::Tool(tool) = item
            && tool.output.is_none()
        {
            tool.output = Some(CUT_OFF.to_owned());
            tool.is_error = true;
            changed.push(index);
        }
    }
    changed
}

/// The tool row for what memory had on a request, and the start of its id.
pub const MEMORY_ROW: &str = "memory_recall";
pub const MEMORY: &str = "memory-";

/// The id prefix of a question that was open when the app closed. Its run is gone, so the answer is sent as a message.
pub const LATE: &str = "late-";

/// The questions of an unanswered `ask` call in the last message that made calls, if `call` is one.
fn open_question(
    history: &[vivianne_core::Message],
    message: &vivianne_core::Message,
    call: &vivianne_core::ToolCall,
) -> Option<Vec<vivianne_interaction::Question>> {
    use vivianne_core::Role;
    if call.name != "ask" {
        return None;
    }
    let last = history
        .iter()
        .rposition(|m| m.role == Role::Assistant && !m.tool_calls.is_empty())?;
    // Nothing has been said since: a person who wrote on instead has moved past it.
    if !std::ptr::eq(&history[last], message)
        || history[last + 1..].iter().any(|m| m.role != Role::Tool)
    {
        return None;
    }
    let answered = history
        .iter()
        .any(|m| m.role == Role::Tool && m.tool_call_id.as_deref() == Some(&call.id));
    if answered {
        return None;
    }
    let questions: Vec<vivianne_interaction::Question> =
        serde_json::from_value(call.args["questions"].clone()).ok()?;
    vivianne_interaction::validate::check_questions(&questions)
        .ok()
        .map(|()| questions)
}

/// What one event did to the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Nothing,
    /// A new item at the end.
    Appended,
    /// An item that was already there grew or finished.
    Updated(usize),
}

/// Records the user's answer to an approval; the index of the item, if it was waiting.
pub fn answer_approval(items: &mut [Item], id: &str, allow: bool) -> Option<usize> {
    let found = items
        .iter_mut()
        .enumerate()
        .find_map(|(index, item)| match item {
            Item::Approval {
                id: waiting,
                answer,
                ..
            } if waiting == id && answer.is_none() => Some((index, answer)),
            _ => None,
        })?;
    *found.1 = Some(allow);
    Some(found.0)
}

/// Records the person's answer to a question; the index of the item, if it was waiting.
pub fn answer_question(
    items: &mut [Item],
    id: &str,
    given: &vivianne_interaction::Answer,
) -> Option<usize> {
    let found = items
        .iter_mut()
        .enumerate()
        .find_map(|(index, item)| match item {
            Item::Question {
                id: waiting,
                answer,
                ..
            } if waiting == id && answer.is_none() => Some((index, answer)),
            _ => None,
        })?;
    *found.1 = Some(given.clone());
    Some(found.0)
}

/// Fold one agent event into the transcript.
pub fn apply(items: &mut Vec<Item>, event: &AgentEvent) -> Change {
    match event {
        AgentEvent::Text(piece) => match items.last_mut() {
            Some(Item::Assistant(text)) => {
                text.push_str(piece);
                Change::Updated(items.len() - 1)
            }
            _ => {
                items.push(Item::Assistant(piece.clone()));
                Change::Appended
            }
        },
        AgentEvent::Thought(piece) => match items.last_mut() {
            _ if piece.is_empty() => Change::Nothing,
            Some(Item::Thought(text)) => {
                text.push_str(piece);
                Change::Updated(items.len() - 1)
            }
            _ => {
                items.push(Item::Thought(piece.clone()));
                Change::Appended
            }
        },
        AgentEvent::ToolStart { id, name, args } => {
            items.push(Item::Tool(ToolItem {
                id: id.clone(),
                name: name.clone(),
                args: args.clone(),
                output: None,
                is_error: false,
                details: None,
            }));
            Change::Appended
        }
        AgentEvent::ToolEnd {
            id,
            output,
            is_error,
            details,
            args,
            ..
        } => {
            let running = items
                .iter_mut()
                .enumerate()
                .rev()
                .find_map(|(index, item)| match item {
                    Item::Tool(tool) if tool.id == *id => Some((index, tool)),
                    _ => None,
                });
            let Some((index, tool)) = running else {
                return Change::Nothing;
            };
            tool.output = Some(output.clone());
            tool.is_error = *is_error;
            tool.details.clone_from(details);
            if let Some(args) = args {
                tool.args.clone_from(args);
            }
            Change::Updated(index)
        }
        AgentEvent::Approval { id, title } => {
            items.push(Item::Approval {
                id: id.clone(),
                title: title.clone(),
                answer: None,
            });
            Change::Appended
        }
        AgentEvent::Question { id, questions } => {
            items.push(Item::Question {
                id: id.clone(),
                questions: questions.clone(),
                answer: None,
            });
            Change::Appended
        }
        AgentEvent::StepLimit => {
            items.push(Item::Alert(
                NoticeKind::Warning,
                "Stopped: step limit reached.".to_owned(),
            ));
            Change::Appended
        }
        AgentEvent::Fallback { to, reason, .. } => {
            items.push(Item::Alert(
                NoticeKind::Warning,
                format!("Switched to {to}: {reason}"),
            ));
            Change::Appended
        }
        AgentEvent::Compacted { before, after } => {
            items.push(Item::Notice(format!(
                "Condensed the earlier conversation to make room ({before} to {after} tokens)."
            )));
            Change::Appended
        }
        AgentEvent::Retrying { .. }
        | AgentEvent::Usage { .. }
        | AgentEvent::Stopped
        | AgentEvent::Done => Change::Nothing,
    }
}

/// What the agent wrote in answer to the last message. A turn that only ran tools wrote nothing, and is not given
/// the one before's.
#[must_use]
pub fn last_reply(items: &[Item]) -> Option<&str> {
    for item in items.iter().rev() {
        match item {
            Item::Assistant(text) => return Some(text),
            Item::User(_) => return None,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
#[path = "items_tests.rs"]
mod tests;
