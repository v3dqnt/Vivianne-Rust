//! What the agent loop needs from memory: the tools the model uses (`remember`, `recall`, `reflect`, `forget`) and
//! the small block of standing facts that goes into every prompt. What is written after a turn is in `capture`.
//!
//! Nothing bulky rides along with every message: recall runs on demand, and only core memory (standing
//! instructions, deliberately saved facts, the user profile) is always in the prompt.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_ai::ai::auth::AuthState;
use vivianne_ai::events::Events;
use vivianne_ai::host::ModelRef;
use vivianne_core::{Message, Role};
use vivianne_tools::{Tool, ToolResult, Toolbox};

use crate::budget;

fn text_result(content: String) -> ToolResult {
    ToolResult {
        is_error: content.starts_with("Error: "),
        content,
        details: None,
    }
}

fn schema_remember() -> Value {
    json!({
        "name": "remember",
        "description": "Save one lasting fact about the user or the project, so it is known in later sessions: what they ask you to remember, a standing rule, a decision with its reason, a correction. One fact per call. Not for what only matters in this conversation.",
        "parameters": {
            "type": "object",
            "properties": {
                "kind": { "type": "string", "enum": ["preference", "decision", "convention", "fact", "correction"], "description": "What sort of thing it is." },
                "scope": { "type": "string", "enum": ["user", "project"], "description": "user: travels with the person into every project. project: stays with this repository." },
                "text": { "type": "string", "description": "The one fact, on its own, at most 300 characters." },
                "why": { "type": "string", "description": "Optional, at most 200 characters: the reason, so a later reader can tell when it stops being true." },
                "key": { "type": "string", "description": "Optional short name. Saving again under the same name replaces the older one." },
                "evidence": { "type": "string", "description": "Optional: the file path or thread message it came from. A web address can only back a fact." }
            },
            "required": ["kind", "scope", "text"]
        }
    })
}

fn schema_recall() -> Value {
    json!({
        "name": "recall",
        "description": "Search what was remembered in earlier sessions: the user's preferences, decisions, and what happened before. Look here before asking the user something they may already have told you.",
        "parameters": {
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "What to look for, in your own words." },
                "as_of": { "type": "string", "description": "Optional: answer as things stood at this date (YYYY-MM-DD)." },
                "depth": { "type": "string", "enum": ["low", "mid", "high"], "description": "How hard to look. Default mid." },
                "max_tokens": { "type": "number", "description": "Most the answer may take." }
            },
            "required": ["query"]
        }
    })
}

fn schema_forget() -> Value {
    json!({
        "name": "forget",
        "description": "Delete one memory that is wrong or that the user asks you to forget, by the id recall shows with it.",
        "parameters": {
            "type": "object",
            "properties": { "id": { "type": "string", "description": "The id shown by recall." } },
            "required": ["id"]
        }
    })
}

fn schema_reflect() -> Value {
    json!({
        "name": "reflect",
        "description": "Answer a question from memory by looking in the right order (the project's pages, then what it has concluded, then raw facts) and saying where the answer came from. Slower than recall; use it for a question that needs putting several memories together.",
        "parameters": {
            "type": "object",
            "properties": { "question": { "type": "string", "description": "The question to answer from memory." } },
            "required": ["question"]
        }
    })
}

/// Everything a memory tool needs: which project's memory, and the services that talk to models.
#[derive(Clone)]
struct Context {
    root: String,
    events: Events,
    model: ModelRef,
}

impl Context {
    /// Sign-in, where the app has it. Without it memory is saved and searched by its words, and no model checks or
    /// works over what is found.
    fn auth(&self) -> Option<Arc<AuthState>> {
        self.events
            .try_state::<Arc<AuthState>>()
            .map(|state| (*state).clone())
    }

    /// Why the tools do nothing, while memory is off for the project.
    async fn off(&self) -> Option<ToolResult> {
        (!crate::state_snapshot(&self.root).await.enabled).then(|| {
            text_result("Error: Memory is off for this project. The user can turn it on in Settings, under Memory.".to_owned())
        })
    }

    /// The model this run works with, else the one that last worked here.
    async fn thinker(&self) -> Option<ModelRef> {
        if !self.model.id.is_empty() {
            return Some(self.model.clone());
        }
        crate::state_snapshot(&self.root).await.last_model
    }
}

struct Remember(Context);
struct Recall(Context);
struct Reflect(Context);
struct Forget(Context);

#[async_trait]
impl Tool for Remember {
    fn name(&self) -> &str {
        "remember"
    }

    fn definition(&self) -> Option<Value> {
        Some(schema_remember())
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        if let Some(off) = self.0.off().await {
            return off;
        }
        let write = match crate::shape::parse(args) {
            Ok(write) => write,
            Err(refusal) => {
                crate::trace::event("remember refused", &refusal);
                return text_result(format!("Error: {refusal}"));
            }
        };
        match crate::remember_write(&self.0.root, &write, self.0.auth()).await {
            // The id rides along in full, so the person can take the memory back from the row it was written in.
            Ok(entry) => ToolResult {
                content: format!(
                    "Remembered: {} (id {}; forget it with that id)",
                    entry.text,
                    entry.id.get(..8).unwrap_or(&entry.id)
                ),
                is_error: false,
                details: Some(json!({ "memory": { "id": entry.id, "text": entry.text } })),
            },
            Err(e) => text_result(format!("Error: {e}")),
        }
    }
}

#[async_trait]
impl Tool for Recall {
    fn name(&self) -> &str {
        "recall"
    }

    fn definition(&self) -> Option<Value> {
        Some(schema_recall())
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let query = args["query"].as_str().unwrap_or_default();
        let as_of = match args["as_of"].as_str().filter(|s| !s.trim().is_empty()) {
            Some(date) => match crate::parse_as_of(date) {
                Some(at) => Some(at),
                None => {
                    return text_result("Error: as_of must be YYYY-MM-DD or YYYY-MM".to_owned());
                }
            },
            None => None,
        };
        if let Some(off) = self.0.off().await {
            return off;
        }
        let auth = self.0.auth();
        let depth = args["depth"]
            .as_str()
            .and_then(budget::Depth::parse)
            .unwrap_or_default();
        let max_tokens = budget::clamp_tokens(
            args["max_tokens"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok()),
            depth,
        );
        // A model checks the matches over, at the depths that call for it.
        let thinker = match auth {
            Some(_) => self.0.thinker().await,
            None => None,
        };
        let reranker = thinker.as_ref().map(|model| crate::RerankerOptions {
            app: &self.0.events,
            model,
            focused_query: Some(query),
        });
        let hits = crate::recall_with(
            &self.0.root,
            true,
            query,
            as_of,
            auth.as_ref(),
            reranker,
            crate::Effort {
                depth,
                patience: None,
                source: "tool",
            },
        )
        .await;
        if hits.is_empty() {
            return text_result("No matching memories found.".to_owned());
        }
        // Labelled by source, so the user's own words outrank an inference when two memories disagree. The id is what
        // `forget` takes, and what `reflect` expands.
        let lines: Vec<String> = hits
            .iter()
            .map(|h| {
                let scope = if h.user_wide { ", about you" } else { "" };
                let id = if h.kind != "external" {
                    format!(" (id {})", h.id.get(..8).unwrap_or(&h.id))
                } else {
                    String::new()
                };
                format!(
                    "- [{}{scope}] {}{id}",
                    crate::evolve::provenance_label(&h.kind),
                    h.text
                )
            })
            .collect();
        let (shown, left) = budget::pack(&lines, max_tokens);
        let mut out = shown.join("\n");
        if left > 0 {
            out.push_str(&format!("\n({left} more not shown: ask with a larger max_tokens, or use reflect for a worked answer)"));
        }
        text_result(out)
    }
}

#[async_trait]
impl Tool for Reflect {
    fn name(&self) -> &str {
        "reflect"
    }

    fn definition(&self) -> Option<Value> {
        Some(schema_reflect())
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let question = args["question"].as_str().unwrap_or_default().trim();
        if question.is_empty() {
            return text_result("Error: question must not be empty".to_owned());
        }
        if let Some(off) = self.0.off().await {
            return off;
        }
        let (Some(model), Some(_)) = (self.0.thinker().await, self.0.auth()) else {
            return text_result(
                "Error: there is no model to reflect with yet; use recall".to_owned(),
            );
        };
        let started = std::time::Instant::now();
        let done = crate::reflect::answer(&self.0.events, &self.0.root, &model, question).await;
        crate::trace::note(match &done {
            Ok(answer) => format!(
                "reflect \"{}\" {}ms: answered in {} characters",
                crate::redact_secrets(&question.chars().take(70).collect::<String>()),
                started.elapsed().as_millis(),
                answer.chars().count()
            ),
            Err(e) => format!("reflect failed {}ms: {e}", started.elapsed().as_millis()),
        });
        text_result(match done {
            Ok(answer) => answer,
            Err(e) => format!("Error: {e}"),
        })
    }
}

#[async_trait]
impl Tool for Forget {
    fn name(&self) -> &str {
        "forget"
    }

    fn definition(&self) -> Option<Value> {
        Some(schema_forget())
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        if let Some(off) = self.0.off().await {
            return off;
        }
        let id = args["id"].as_str().unwrap_or_default();
        let done = crate::forget_id(&self.0.root, id).await;
        match &done {
            Ok(text) => crate::trace::event("forget", text),
            Err(e) => crate::trace::event("forget refused", e),
        }
        text_result(match done {
            Ok(text) => format!("Forgot: {text}"),
            Err(e) => format!("Error: {e}"),
        })
    }
}

/// Gives the toolbox the memory tools for the project at `root`. `model` is the one `reflect` thinks with.
pub fn add_tools(toolbox: &mut Toolbox, root: &str, events: &Events, model: ModelRef) {
    let context = Context {
        root: root.to_owned(),
        events: events.clone(),
        model,
    };
    toolbox.add(Remember(context.clone()));
    toolbox.add(Recall(context.clone()));
    toolbox.add(Reflect(context.clone()));
    toolbox.add(Forget(context));
}

/// What a turn did, from its messages: the files changed, the commands run, and the last thing said. Deterministic,
/// with no model call.
pub(crate) fn what_was_done(new_messages: &[Message]) -> Vec<String> {
    let mut touched: Vec<String> = Vec::new();
    let mut commands: Vec<String> = Vec::new();
    let mut final_text = String::new();
    for message in new_messages.iter().filter(|m| m.role == Role::Assistant) {
        for call in &message.tool_calls {
            match call.name.as_str() {
                "write" | "edit" => {
                    if let Some(path) = call.args["path"].as_str()
                        && !touched.iter().any(|t| t == path)
                    {
                        touched.push(path.to_owned());
                    }
                }
                "shell" => {
                    if let Some(command) = call.args["command"].as_str() {
                        commands.push(command.chars().take(80).collect());
                    }
                }
                _ => {}
            }
        }
        // The last thing said wins.
        if !message.text.trim().is_empty() {
            final_text.clone_from(&message.text);
        }
    }
    let mut parts = Vec::new();
    if !touched.is_empty() {
        parts.push(format!("Touched: {}", touched.join(", ")));
    }
    if !commands.is_empty() {
        parts.push(format!("Ran: {}", commands.join("; ")));
    }
    if !final_text.trim().is_empty() {
        parts.push(format!(
            "Result: {}",
            final_text.trim().chars().take(400).collect::<String>()
        ));
    }
    parts
}

/// The standing facts for this project's prompt, or `None` when memory is off.
pub async fn core_block(root: &str) -> Option<String> {
    crate::evolve::core_block(root).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_carries_its_own_definition_so_the_toolbox_can_offer_it() {
        let mut toolbox = Toolbox::new(std::path::Path::new("."));
        add_tools(&mut toolbox, "/p", &Events::new(), ModelRef::default());
        let names: Vec<String> = toolbox.definitions().into_iter().map(|d| d.name).collect();
        assert_eq!(names, ["remember", "recall", "reflect", "forget"]);
    }
}
