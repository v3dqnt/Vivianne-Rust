//! The one tool the model sees for the council: it parses arguments, asks `Council`, and words the answer. Nothing
//! else — the merging and the round limits live in `super::merge` and `crate::advisor::rounds`.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_tools::{Tool, ToolResult};

use crate::advisor::{Outcome, Step};

use super::Council;

fn strings(args: &Value, name: &str) -> Vec<String> {
    args[name]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::trim))
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn list(items: &[String]) -> String {
    items.iter().fold(String::new(), |mut out, item| {
        out.push_str("- ");
        out.push_str(item);
        out.push('\n');
        out
    })
}

fn row(question: &str, facts: &[String], call: &str, points: &[String], needs: &[String]) -> Value {
    json!({ "council": { "question": question, "facts": facts, "verdict": call, "points": points, "needs": needs } })
}

#[derive(Debug)]
pub struct CouncilReview(pub Arc<Council>);

#[async_trait]
impl Tool for CouncilReview {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        "council_review"
    }

    fn definition(&self) -> Option<Value> {
        Some(json!({
            "name": "council_review",
            "description": "Have the LLM council — several different models and coding agents, each from a different provider — review finished work at once. Use it for a decision that is worth several independent opinions, not a single advisor's. Bring every relevant fact, each a short statement with its source. If it says need_facts, find those out with your own tools and call again.",
            "parameters": {
                "type": "object",
                "properties": {
                    "question": { "type": "string", "description": "What you want the council to judge." },
                    "facts": { "type": "array", "items": { "type": "string" }, "description": "Facts you gathered, each with where it came from." },
                    "draft": { "type": "string", "description": "The work to review, if there is a draft (a plan, a change, an answer)." }
                },
                "required": ["question", "facts"]
            }
        }))
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let Some(question) = args["question"]
            .as_str()
            .map(str::trim)
            .filter(|q| !q.is_empty())
        else {
            return ToolResult::error("question is required.");
        };
        let facts = strings(args, "facts");
        let draft = args["draft"].as_str();
        match self.0.review(question, &facts, draft).await {
            Outcome::Unavailable(why) => ToolResult::error(format!(
                "The council could not be reached: {why}. Carry on without it and say so; do not claim it reviewed this."
            )),
            Outcome::Heard(Step::Done(v)) => ToolResult {
                content: format!(
                    "Council verdict: {}.\n{}",
                    v.call.name(),
                    if v.points.is_empty() {
                        String::new()
                    } else {
                        format!("Points, each tagged with who said it:\n{}", list(&v.points))
                    }
                ),
                is_error: false,
                details: Some(row(question, &facts, v.call.name(), &v.points, &[])),
            },
            Outcome::Heard(Step::Ask(needs)) => ToolResult {
                content: format!(
                    "Council verdict: need_facts. Find these out with your own tools, then call council_review again with them in facts:\n{}",
                    list(&needs)
                ),
                is_error: false,
                details: Some(row(question, &facts, "need_facts", &[], &needs)),
            },
            Outcome::Heard(Step::GiveUp(needs)) => ToolResult {
                content: format!(
                    "The council kept asking for facts and the discussion is closed. Still open:\n{}Decide without it, and tell the person what was left open.",
                    list(&needs)
                ),
                is_error: false,
                details: Some(row(question, &facts, "no_progress", &needs, &[])),
            },
        }
    }
}
