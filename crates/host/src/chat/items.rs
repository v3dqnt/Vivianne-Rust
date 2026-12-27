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
    /// A live voice call made in this thread: what was said, what it handed to the agent, and its recording.
    Call(super::calls::Call),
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
            // What work they handed over came to is said to have come from there.
            Role::User if crate::chat::controller::is_from_computers(message) => {
                items.push(Item::Notice(crate::chat::controller::note_of(
                    &message.text,
                )));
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
        // Told to the app on its own, as a toast: a reminder the agent got is not part of the conversation.
        AgentEvent::Retrying { .. }
        | AgentEvent::Nudge { .. }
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
mod tests {
    #[test]
    fn an_item_reaches_the_interface_with_its_kind() {
        let value = serde_json::to_value(super::Item::User("hi".to_owned())).unwrap();
        assert_eq!(value, serde_json::json!({"kind": "user", "value": "hi"}));
    }

    use serde_json::json;

    use super::*;

    fn tool_start(id: &str) -> AgentEvent {
        AgentEvent::ToolStart {
            id: id.into(),
            name: "grep".into(),
            args: json!({"pattern": "x"}),
        }
    }

    fn tool_end(id: &str, output: &str, is_error: bool) -> AgentEvent {
        AgentEvent::ToolEnd {
            id: id.into(),
            name: "grep".into(),
            output: output.into(),
            is_error,
            details: Some(json!({"matches": 1})),
            args: None,
        }
    }

    #[allow(unnameable_test_items)]
    #[test]
    fn reasoning_grows_its_own_row_and_the_reply_starts_another() {
        let mut items = Vec::new();
        apply(&mut items, &AgentEvent::Thought("Let me ".into()));
        apply(&mut items, &AgentEvent::Thought("look.".into()));
        apply(&mut items, &AgentEvent::Text("Done.".into()));
        assert_eq!(
            items,
            [
                Item::Thought("Let me look.".into()),
                Item::Assistant("Done.".into())
            ]
        );
        #[allow(dead_code, unnameable_test_items)]
        #[test]
        fn what_memory_had_on_a_request_comes_back_as_its_own_row_not_as_something_the_person_said()
        {
            use vivianne_core::context::ContextSource;
            use vivianne_core::{Message, Role};
            let history = vec![
                Message::new(Role::User, "fix the parser"),
                Message::context("Earlier: the parser is in src/p.rs", ContextSource::Memory),
                Message::assistant("on it", vec![]),
            ];
            let items = from_history(&history);
            assert!(matches!(&items[0], Item::User(_)));
            assert!(
                matches!(&items[1], Item::Tool(t) if t.name == MEMORY_ROW && t.output.as_deref() == Some("Earlier: the parser is in src/p.rs"))
            );
            assert!(matches!(&items[2], Item::Assistant(_)));
        }

        #[allow(dead_code)]
        #[test]
        fn a_question_open_when_the_app_closed_comes_back_open_and_an_answered_one_does_not() {
            use vivianne_core::{Message, Role, ToolCall};
            let ask = |id: &str| ToolCall {
                id: id.into(),
                name: "ask".into(),
                args: json!({"questions": [{"id": "db", "question": "Which database?", "options": [{"label": "sqlite"}, {"label": "postgres"}]}]}),
            };
            let open = vec![
                Message::new(Role::User, "build it"),
                Message::assistant("", vec![ask("c1")]),
            ];
            let items = from_history(&open);
            assert!(
                matches!(&items[1], Item::Question { id, answer: None, .. } if id == "late-c1")
            );
            assert_eq!(items.len(), 2, "no row for the call that is asked again");

            let answered = vec![
                Message::new(Role::User, "build it"),
                Message::assistant("", vec![ask("c1")]),
                Message::tool_result("c1", "Which database? (db): sqlite"),
                Message::assistant("sqlite then", vec![]),
            ];
            assert!(
                from_history(&answered)
                    .iter()
                    .all(|i| !matches!(i, Item::Question { .. }))
            );

            // An earlier question, a later turn already moved on: not asked again.
            let moved_on = vec![
                Message::assistant("", vec![ask("c0")]),
                Message::new(Role::User, "never mind"),
                Message::assistant(
                    "",
                    vec![ToolCall {
                        id: "c2".into(),
                        name: "read".into(),
                        args: json!({}),
                    }],
                ),
            ];
            let wrote_on = vec![
                Message::assistant("", vec![ask("c3")]),
                Message::new(Role::User, "skip that"),
            ];
            assert!(
                from_history(&wrote_on)
                    .iter()
                    .all(|i| !matches!(i, Item::Question { .. }))
            );
            assert!(
                from_history(&moved_on)
                    .iter()
                    .all(|i| !matches!(i, Item::Question { .. }))
            );
        }
    }

    #[test]
    fn a_saved_conversation_comes_back_as_messages_and_tool_rows_without_the_checkpoint() {
        use vivianne_core::{Message, Role, ToolCall};
        let call = ToolCall {
            id: "c".into(),
            name: "read".into(),
            args: json!({"path": "a.rs"}),
        };
        let history = vec![
            Message::new(Role::User, "<compacted_history>\nsummary"),
            Message::new(Role::User, "look at a.rs"),
            Message::assistant("ok", vec![call]),
            Message::tool_result("c", "error: no such file"),
            Message::assistant("it is missing", vec![]),
        ];
        let items = from_history(&history);
        assert_eq!(items.len(), 4);
        assert!(matches!(&items[0], Item::User(t) if t == "look at a.rs"));
        assert!(
            matches!(&items[2], Item::Tool(t) if t.is_error && t.output.as_deref() == Some("error: no such file"))
        );
        assert!(matches!(&items[3], Item::Assistant(t) if t == "it is missing"));
    }

    #[test]
    fn a_call_nobody_answered_is_not_shown_as_running_and_a_run_that_ends_settles_its_rows() {
        use vivianne_core::{Message, Role, ToolCall};
        let call = ToolCall {
            id: "c".into(),
            name: "consult_advisor".into(),
            args: json!({}),
        };
        let history = vec![
            Message::new(Role::User, "go"),
            Message::assistant("", vec![call]),
        ];
        let items = from_history(&history);
        assert!(
            matches!(&items[1], Item::Tool(t) if t.output.as_deref() == Some(CUT_OFF) && t.is_error)
        );

        let mut live = Vec::new();
        apply(&mut live, &tool_start("1"));
        apply(&mut live, &tool_start("2"));
        apply(&mut live, &tool_end("1", "ok", false));
        assert_eq!(settle(&mut live), vec![1]);
        assert!(settle(&mut live).is_empty());
        assert!(
            matches!(&live[0], Item::Tool(t) if t.output.as_deref() == Some("ok") && !t.is_error)
        );
    }

    #[test]
    fn text_pieces_grow_one_assistant_item() {
        let mut items = vec![Item::User("hi".into())];
        apply(&mut items, &AgentEvent::Text("Hel".into()));
        apply(&mut items, &AgentEvent::Text("lo".into()));
        assert_eq!(
            items,
            vec![Item::User("hi".into()), Item::Assistant("Hello".into())]
        );
    }

    #[test]
    fn text_after_a_tool_starts_a_new_assistant_item() {
        let mut items = Vec::new();
        apply(&mut items, &AgentEvent::Text("a".into()));
        apply(&mut items, &tool_start("1"));
        apply(&mut items, &AgentEvent::Text("b".into()));
        assert_eq!(items.len(), 3);
        assert_eq!(items[2], Item::Assistant("b".into()));
    }

    #[test]
    fn tool_end_fills_in_the_matching_tool_with_its_details() {
        let mut items = Vec::new();
        apply(&mut items, &tool_start("1"));
        apply(&mut items, &tool_start("2"));
        apply(&mut items, &tool_end("1", "boom", true));
        let Item::Tool(first) = &items[0] else {
            panic!("not a tool")
        };
        let Item::Tool(second) = &items[1] else {
            panic!("not a tool")
        };
        assert_eq!(
            (first.output.as_deref(), first.is_error),
            (Some("boom"), true)
        );
        assert_eq!(first.details, Some(json!({"matches": 1})));
        assert_eq!(second.output, None);
        assert_eq!(first.args["pattern"], "x");
    }

    #[test]
    fn each_event_says_what_it_changed() {
        let mut items = Vec::new();
        assert_eq!(
            apply(&mut items, &AgentEvent::Text("a".into())),
            Change::Appended
        );
        assert_eq!(
            apply(&mut items, &AgentEvent::Text("b".into())),
            Change::Updated(0)
        );
        assert_eq!(apply(&mut items, &tool_start("1")), Change::Appended);
        assert_eq!(
            apply(&mut items, &tool_end("1", "ok", false)),
            Change::Updated(1)
        );
        assert_eq!(
            apply(&mut items, &tool_end("gone", "ok", false)),
            Change::Nothing
        );
        assert_eq!(apply(&mut items, &AgentEvent::Done), Change::Nothing);
    }

    #[test]
    fn step_limit_adds_a_notice() {
        let mut items = Vec::new();
        apply(&mut items, &AgentEvent::StepLimit);
        assert!(matches!(
            items.as_slice(),
            [Item::Alert(NoticeKind::Warning, _)]
        ));
    }

    #[test]
    fn only_a_problem_or_a_warning_leads_with_a_word() {
        assert_eq!(NoticeKind::Error.label(), Some("Error"));
        assert_eq!(NoticeKind::Warning.label(), Some("Warning"));
        assert_eq!(NoticeKind::Info.label(), None);
    }

    #[test]
    fn a_tool_end_with_arguments_replaces_the_ones_from_its_start() {
        let mut items = Vec::new();
        apply(&mut items, &tool_start("t"));
        let end = AgentEvent::ToolEnd {
            id: "t".into(),
            name: "edit".into(),
            output: "ok".into(),
            is_error: false,
            details: None,
            args: Some(json!({"old_string": "a", "new_string": "b"})),
        };
        apply(&mut items, &end);
        let Item::Tool(tool) = &items[0] else {
            panic!("not a tool")
        };
        assert_eq!(tool.args["new_string"], "b");
    }

    #[test]
    fn an_approval_waits_until_answered_and_is_answered_once() {
        let mut items = Vec::new();
        let ask = AgentEvent::Approval {
            id: "a1".into(),
            title: "Run tests".into(),
        };
        assert_eq!(apply(&mut items, &ask), Change::Appended);
        assert_eq!(answer_approval(&mut items, "a1", true), Some(0));
        assert_eq!(answer_approval(&mut items, "a1", false), None);
        assert_eq!(answer_approval(&mut items, "other", true), None);
        assert!(matches!(
            &items[0],
            Item::Approval {
                answer: Some(true),
                ..
            }
        ));
    }
}
