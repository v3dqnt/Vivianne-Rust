//! One turn with a coding agent, and how its events become the chat's.

use std::sync::{Arc, PoisonError};

use serde_json::json;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use vivianne_core::{Message, Role};
use vivianne_providers::acp::{Acp, AcpEvent, Line, Outcome, PromptPart, Reply, TurnRequest};
use vivianne_runtime::AgentEvent;

use super::session::Approvals;

/// One turn with a coding agent, and how its events become the chat's.
pub(super) struct HarnessTurn {
    pub(super) acp: Arc<Acp>,
    pub(super) id: String,
    pub(super) thread: String,
    pub(super) cwd: String,
    pub(super) text: String,
    /// What memory has to tell the agent with this message: it has none of its own for this project.
    pub(super) known: Option<String>,
    pub(super) earlier: Vec<Line>,
    pub(super) approvals: Approvals,
    /// Look but do not change: the agent is held to its own read-only plan mode.
    pub(super) plan_mode: bool,
    pub(super) bypass: bool,
}

impl HarnessTurn {
    /// Runs the turn, sending its events on. Returns what the agent said and the failure, if any.
    pub(super) async fn run(
        self,
        events: &mpsc::UnboundedSender<AgentEvent>,
        stop: &CancellationToken,
    ) -> (String, Option<String>) {
        let (acp_tx, mut acp_rx) = mpsc::unbounded_channel();
        let prompt = prompt_of(self.known.as_deref(), &self.text);
        // The agent gets Vivianne's own tools, and the MCP servers the user has added, beside its own.
        let (servers, kept) = super::own_tools::servers().await;
        let own =
            super::own_tools::for_turn(std::path::Path::new(&self.cwd), self.plan_mode, &kept);
        let request = TurnRequest {
            prompt: &prompt,
            earlier: &self.earlier,
            plan_mode: self.plan_mode,
            bypass: self.bypass,
            mcp_servers: &servers,
            own: Some(own),
        };
        let turn = async {
            let outcome = self
                .acp
                .run_turn(&self.thread, &self.id, &self.cwd, &request, &acp_tx, stop)
                .await;
            drop(acp_tx);
            outcome
        };
        let forward = async {
            // Saved the way it reads: words a tool call split stay separate paragraphs.
            let mut reply = Reply::default();
            let mut plans = 0_u32;
            while let Some(event) = acp_rx.recv().await {
                reply.hear(&event);
                if let AcpEvent::Plan(_) = &event {
                    plans += 1;
                }
                for mapped in self.map(event, plans) {
                    let _ = events.send(mapped);
                }
            }
            reply.text
        };
        let (outcome, reply) = tokio::join!(turn, forward);
        let error = match outcome.map(|end| end.outcome) {
            Ok(Outcome::Finished) => {
                let _ = events.send(AgentEvent::Done);
                None
            }
            Ok(Outcome::Stopped) => {
                let _ = events.send(AgentEvent::Stopped);
                None
            }
            Ok(Outcome::Failed(why)) | Err(why) => Some(why),
        };
        (reply, error)
    }

    /// The chat's events for one of the agent's.
    fn map(&self, event: AcpEvent, plans: u32) -> Vec<AgentEvent> {
        match event {
            AcpEvent::Text(piece) => vec![AgentEvent::Text(piece)],
            AcpEvent::Thought(piece) => vec![AgentEvent::Thought(piece)],
            AcpEvent::ToolStart { id, name, args } => {
                vec![AgentEvent::ToolStart { id, name, args }]
            }
            AcpEvent::ToolEnd {
                id,
                name,
                args,
                output,
                is_error,
            } => {
                vec![AgentEvent::ToolEnd {
                    id,
                    name,
                    output,
                    is_error,
                    details: None,
                    args: Some(args),
                }]
            }
            AcpEvent::Notice {
                title,
                text,
                is_error,
            } => {
                let id = format!("notice-{}-{plans}", self.thread);
                let args =
                    json!({ "title": title, "severity": if is_error { "error" } else { "info" } });
                vec![
                    AgentEvent::ToolStart {
                        id: id.clone(),
                        name: "notice".to_owned(),
                        args,
                    },
                    AgentEvent::ToolEnd {
                        id,
                        name: "notice".to_owned(),
                        output: text,
                        is_error,
                        details: None,
                        args: None,
                    },
                ]
            }
            // A plan that was removed leaves nothing to draw.
            AcpEvent::Plan(text) if text.is_empty() => Vec::new(),
            // The plan draws as the checklist tool does.
            AcpEvent::Plan(text) => {
                let id = format!("plan-{}-{plans}", self.thread);
                vec![
                    AgentEvent::ToolStart {
                        id: id.clone(),
                        name: "todo_write".to_owned(),
                        args: json!({}),
                    },
                    AgentEvent::ToolEnd {
                        id,
                        name: "todo_write".to_owned(),
                        output: text,
                        is_error: false,
                        details: None,
                        args: None,
                    },
                ]
            }
            AcpEvent::Usage(spent) => vec![AgentEvent::Usage {
                provider: spent.provider,
                model: spent.model,
                input: spent.input,
                output: spent.output,
                cache_read: spent.cache_read,
                cache_write: spent.cache_write,
                cost: spent.cost,
            }],
            AcpEvent::Permission(request) => {
                let title = request.why.clone().unwrap_or_else(|| {
                    format!("The coding agent wants to use {}", request.tool.name)
                });
                let id = format!("ask-{}", uuid::Uuid::new_v4());
                self.approvals
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(id.clone(), request);
                vec![AgentEvent::Approval { id, title }]
            }
        }
    }
}

/// The conversation as what a coding agent that joined late is told: who said what, in words.
pub(super) fn lines_of(history: &[Message]) -> Vec<Line> {
    history
        .iter()
        .filter(|m| m.context.is_none())
        .filter_map(|m| match m.role {
            Role::User => Some(Line {
                who: "User",
                text: m.text.clone(),
            }),
            Role::Assistant => Some(Line {
                who: "Assistant",
                text: m.text.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// What the agent is sent: what memory has to tell it, if anything, then the message.
fn prompt_of(known: Option<&str>, text: &str) -> Vec<PromptPart> {
    known
        .into_iter()
        .chain([text])
        .map(|part| PromptPart::Text(part.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_memory_knows_goes_to_a_coding_agent_ahead_of_the_message() {
        let words = |parts: Vec<PromptPart>| -> Vec<String> {
            parts
                .into_iter()
                .map(|p| match p {
                    PromptPart::Text(t) => t,
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        assert_eq!(
            words(prompt_of(Some("<core_memory>"), "go")),
            ["<core_memory>", "go"]
        );
        assert_eq!(words(prompt_of(None, "go")), ["go"]);
    }

    #[test]
    fn a_late_agent_is_told_what_the_user_and_assistant_said_and_nothing_else() {
        let history = vec![
            Message::new(Role::User, "hi".to_owned()),
            Message::assistant("hello".to_owned(), Vec::new()),
            Message::tool_result("c1", "output".to_owned()),
        ];
        let lines = lines_of(&history);
        assert_eq!(
            lines,
            vec![
                Line {
                    who: "User",
                    text: "hi".into()
                },
                Line {
                    who: "Assistant",
                    text: "hello".into()
                }
            ]
        );
    }
}
