//! How a task in the Superbot's section says it belongs in a project after all: the phone then shows its coding card.

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_tools::{Tool, ToolResult};

/// The name the worker listens for.
pub const NEEDS_PROJECT: &str = "needs_project";

#[derive(Debug, Clone, Copy)]
pub struct NeedsProject;

#[async_trait]
impl Tool for NeedsProject {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        NEEDS_PROJECT
    }

    fn definition(&self) -> Option<Value> {
        Some(json!({
            "name": NEEDS_PROJECT,
            "description": "Call this and stop when the task turns out to be work on one of the person's code projects. They are then asked how to run it there.",
            "parameters": {
                "type": "object",
                "properties": { "why": { "type": "string", "description": "What in which project, in one sentence." } },
                "required": ["why"]
            }
        }))
    }

    async fn execute(&self, _args: &Value, _cwd: &str) -> ToolResult {
        ToolResult::ok("They have been asked. Stop now and say so in one sentence.".to_owned())
    }
}
