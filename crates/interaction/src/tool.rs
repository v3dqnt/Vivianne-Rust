//! The `ask` tool: what the model calls to put one to four questions to the person, and how their answer reads back.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_tools::{Tool, ToolResult};

use crate::broker::{Broker, Refusal};
use crate::types::{Answer, Question};
use crate::validate::check_questions;

/// A question has no deadline of its own, because a person is the one thing it waits on. This only stops a call that
/// nobody ever came back to from holding a run for ever.
const NOBODY_CAME_BACK: Duration = Duration::from_hours(7 * 24);

fn diagram_schema() -> Value {
    json!({
        "type": "object",
        "description": "A small picture of boxes and arrows: at most 12 nodes and 20 edges, labels of at most 80 characters.",
        "properties": {
            "nodes": { "type": "array", "items": { "type": "object", "properties": {
                "id": { "type": "string" },
                "label": { "type": "string" },
                "kind": { "type": "string", "enum": ["box", "service", "store", "person", "note"] }
            }, "required": ["id", "label"] } },
            "edges": { "type": "array", "items": { "type": "object", "properties": {
                "from": { "type": "string" },
                "to": { "type": "string" },
                "label": { "type": "string" },
                "style": { "type": "string", "enum": ["solid", "dashed"] }
            }, "required": ["from", "to"] } },
            "layout": { "type": "string", "enum": ["left_to_right", "top_to_bottom"] }
        },
        "required": ["nodes"]
    })
}

/// The tool's definition, as the model sees it.
#[must_use]
pub fn definition() -> Value {
    json!({
        "name": "ask",
        "description": "Ask the person one to four questions, with options they can pick, and wait for the answers. Ask when the choice changes what gets built and you cannot find the answer yourself: look in memory and the project first. Do not ask what you can decide, and do not ask for permission to continue. A diagram on a question or an option shows what choosing it means.",
        "parameters": {
            "type": "object",
            "properties": {
                "questions": {
                    "type": "array",
                    "description": "One to four questions.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "id": { "type": "string", "description": "A short name for the question, echoed in the answer." },
                            "question": { "type": "string", "description": "The question itself, at most 300 characters." },
                            "header": { "type": "string", "description": "A heading of a few words." },
                            "detail": { "type": "string", "description": "Context that does not belong in an option." },
                            "options": { "type": "array", "description": "Two to six options; leave out for a written answer.", "items": { "type": "object", "properties": {
                                "label": { "type": "string" },
                                "description": { "type": "string", "description": "One sentence on what choosing it means." },
                                "diagram": diagram_schema()
                            }, "required": ["label"] } },
                            "multiSelect": { "type": "boolean", "description": "More than one option may be chosen." },
                            "diagram": diagram_schema()
                        },
                        "required": ["id", "question"]
                    }
                }
            },
            "required": ["questions"]
        }
    })
}

/// How the answers read to the model: each question, then what was chosen, written, or that it was skipped.
#[must_use]
pub fn render(questions: &[Question], answer: &Answer) -> String {
    let mut lines = Vec::new();
    for q in questions {
        let given = answer.answers.iter().find(|a| a.id == q.id);
        let said = match given {
            None => "skipped".to_owned(),
            Some(a) if a.skipped() => "skipped".to_owned(),
            Some(a) => {
                let mut parts = a.selected.clone();
                parts.extend(a.custom.iter().map(|c| format!("(in their own words) {c}")));
                parts.join("; ")
            }
        };
        lines.push(format!("{} ({}): {said}", q.question, q.id));
    }
    lines.join("\n")
}

fn refusal_text(why: Refusal) -> &'static str {
    match why {
        Refusal::NobodyThere => {
            "nobody is here to answer. Decide for yourself, and say in your reply what you assumed."
        }
        Refusal::TooMany => {
            "you have asked enough questions this turn. Decide for yourself, and say what you assumed."
        }
        Refusal::Withdrawn => "the question was withdrawn before it was answered.",
    }
}

/// The tool, over a broker the agent loop also holds.
#[derive(Debug, Clone)]
pub struct AskTool(pub Broker);

#[async_trait]
impl Tool for AskTool {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        "ask"
    }

    fn definition(&self) -> Option<Value> {
        Some(definition())
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let questions: Vec<Question> = match serde_json::from_value(args["questions"].clone()) {
            Ok(q) => q,
            Err(e) => return ToolResult::error(format!("questions do not fit: {e}")),
        };
        if let Err(why) = check_questions(&questions) {
            return ToolResult::error(why);
        }
        match self.0.ask(questions.clone()).await {
            Ok(answer) => ToolResult {
                content: render(&questions, &answer),
                is_error: false,
                details: serde_json::to_value(&answer).ok(),
            },
            Err(why) => ToolResult::error(refusal_text(why)),
        }
    }

    fn timeout(&self) -> Option<Duration> {
        Some(NOBODY_CAME_BACK)
    }
}

#[cfg(test)]
#[path = "tool_tests.rs"]
mod tests;
