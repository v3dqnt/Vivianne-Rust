//! The two tools the model sees: they parse arguments, ask `Advisory`, and word the answer. Nothing else.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_tools::{Tool, ToolResult};

use super::{Advisory, Outcome, Step};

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

/// What the person sees in the Advisor row.
fn row(question: &str, facts: &[String], call: &str, points: &[String], needs: &[String]) -> Value {
    json!({ "advisor": { "question": question, "facts": facts, "verdict": call, "points": points, "needs": needs } })
}

#[derive(Debug)]
pub struct ConsultAdvisor(pub Arc<Advisory>);

#[async_trait]
impl Tool for ConsultAdvisor {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        "consult_advisor"
    }

    fn definition(&self) -> Option<Value> {
        Some(json!({
            "name": "consult_advisor",
            "description": "Ask the advisor, a second model that sees this whole conversation, to judge a decision or a plan. Bring every relevant fact, each a short statement with its source. If it says need_facts, find those out with your own tools and call again.",
            "parameters": {
                "type": "object",
                "properties": {
                    "question": { "type": "string", "description": "What you want judged." },
                    "facts": { "type": "array", "items": { "type": "string" }, "description": "Facts you gathered, each with where it came from." },
                    "draft": { "type": "string", "description": "A plan or change to judge, if there is one." }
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
        match self.0.round(question, &facts, draft).await {
            Outcome::Unavailable(why) => ToolResult::error(format!(
                "The advisor could not be reached: {why}. Carry on without it and say so; do not claim it agreed."
            )),
            Outcome::Heard(Step::Done(v)) => ToolResult {
                content: format!(
                    "Advisor verdict: {}.\n{}",
                    v.call.name(),
                    if v.points.is_empty() {
                        String::new()
                    } else {
                        format!("Points:\n{}", list(&v.points))
                    }
                ),
                is_error: false,
                details: Some(row(question, &facts, v.call.name(), &v.points, &[])),
            },
            Outcome::Heard(Step::Ask(needs)) => ToolResult {
                content: format!(
                    "Advisor verdict: need_facts. Find these out with your own tools, then call consult_advisor again with them in facts:\n{}",
                    list(&needs)
                ),
                is_error: false,
                details: Some(row(question, &facts, "need_facts", &[], &needs)),
            },
            Outcome::Heard(Step::GiveUp(needs)) => ToolResult {
                content: format!(
                    "The advisor kept asking for facts and the discussion is closed. Still open:\n{}Decide without it, and tell the person what was left open.",
                    list(&needs)
                ),
                is_error: false,
                details: Some(row(question, &facts, "no_progress", &needs, &[])),
            },
        }
    }
}

#[derive(Debug)]
pub struct PresentPlan(pub Arc<Advisory>);

#[async_trait]
impl Tool for PresentPlan {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        "present_plan"
    }

    fn definition(&self) -> Option<Value> {
        Some(json!({
            "name": "present_plan",
            "description": "Send the plan to be reviewed before the person sees it. Call it with the whole plan; the person sees the plan as a plan card with the review. Never write a plan only in a reply.",
            "parameters": {
                "type": "object",
                "properties": {
                    "plan": { "type": "string", "description": "The whole plan." },
                    "facts": { "type": "array", "items": { "type": "string" }, "description": "Facts the plan rests on, each with its source." }
                },
                "required": ["plan"]
            }
        }))
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let Some(plan) = args["plan"]
            .as_str()
            .map(str::trim)
            .filter(|p| !p.is_empty())
        else {
            return ToolResult::error("plan is required: the whole plan.");
        };
        let facts = strings(args, "facts");
        let q =
            "Review this plan before the person sees it. Is it sound, and does it fit the facts?";
        match self.0.round(q, &facts, Some(plan)).await {
            Outcome::Unavailable(why) => ToolResult {
                content: format!(
                    "NOT REVIEWED ({why}). The plan card says it was not reviewed. The person sees the plan as a plan card with this review; do not repeat it, reply with one short sentence."
                ),
                is_error: false,
                details: Some(row(q, &facts, "not_reviewed", &[why], &[])),
            },
            Outcome::Heard(Step::Done(v)) if v.call == super::Call::Approve => ToolResult {
                content: if v.points.is_empty() {
                    "REVIEWED: the advisor approved. The plan card is marked as reviewed. The person sees the plan as a plan card with this review; do not repeat it, reply with one short sentence.".to_owned()
                } else {
                    format!(
                        "REVIEWED: the advisor approved, with these notes. The plan card is marked as reviewed and shows them. The person sees the plan as a plan card with this review; do not repeat it, reply with one short sentence.\n{}",
                        list(&v.points)
                    )
                },
                is_error: false,
                details: Some(row(q, &facts, "approve", &v.points, &[])),
            },
            Outcome::Heard(Step::Done(v)) => ToolResult {
                content: format!(
                    "OPEN POINTS from the advisor. Change the plan to meet them and call present_plan again, or leave it: the plan card shows them beside it. The person sees the plan as a plan card with this review; do not repeat it, reply with one short sentence.\n{}",
                    list(&v.points)
                ),
                is_error: false,
                details: Some(row(q, &facts, "revise", &v.points, &[])),
            },
            Outcome::Heard(Step::Ask(needs)) => ToolResult {
                content: format!(
                    "The advisor needs facts before it can review. Find these out, then call present_plan again with them in facts:\n{}",
                    list(&needs)
                ),
                is_error: false,
                details: Some(row(q, &facts, "need_facts", &[], &needs)),
            },
            Outcome::Heard(Step::GiveUp(needs)) => ToolResult {
                content: format!(
                    "NOT FULLY REVIEWED: the advisor kept asking and the discussion is closed. The plan card shows these left open. The person sees the plan as a plan card with this review; do not repeat it, reply with one short sentence.\n{}",
                    list(&needs)
                ),
                is_error: false,
                details: Some(row(q, &facts, "open", &needs, &[])),
            },
        }
    }
}
