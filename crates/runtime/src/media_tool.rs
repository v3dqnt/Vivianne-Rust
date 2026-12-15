//! `generate_media`: the agent makes a picture, a video clip or speech with the model the person picked for that kind
//! in Settings (fal.ai or Higgsfield). There are no defaults: a kind with no pick is off, and with no pick at all the
//! tool is not given to the agent (see [`GenerateMedia::available`]). It spends the person's credits, so it asks first.
//! The files are kept under `~/.viv/agent/media/`, never in the project; the chat shows them from the lines this tool
//! answers with (`Saved image to <path>`).

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_ai::ai::media::{self, Kind, Service};
use vivianne_tools::builtin::{Tool, ToolResult};

#[derive(Debug, Default)]
pub struct GenerateMedia;

pub const NAME: &str = "generate_media";

/// The longest prompt sent on.
const LONGEST_PROMPT: usize = 4000;

impl GenerateMedia {
    /// Whether any kind has a model picked and a key, so the tool is worth offering.
    #[must_use]
    pub fn available() -> bool {
        !media::ready_kinds().is_empty()
    }
}

#[async_trait]
impl Tool for GenerateMedia {
    fn name(&self) -> &str {
        NAME
    }

    fn definition(&self) -> Option<Value> {
        let ready = media::ready_kinds();
        let kinds: Vec<&str> = ready.iter().map(|(k, _)| k.name()).collect();
        let models = ready
            .iter()
            .map(|(k, p)| format!("{}: {}", k.name(), p.model))
            .collect::<Vec<_>>()
            .join(", ");
        Some(json!({
            "name": NAME,
            "description": format!("Make media with the user's chosen hosted model ({models}) and show it in the chat. Costs the user's credits, so only when they ask for it. Saved outside the project; copy it in if they want it there."),
            "parameters": {
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": kinds },
                    "prompt": { "type": "string", "description": "What to make; for audio, the words to speak." },
                    "input": { "type": "object", "description": "More of the model's own inputs, e.g. {\"image_size\": \"landscape_16_9\"} or {\"duration\": \"4s\"}." }
                },
                "required": ["kind", "prompt"]
            }
        }))
    }

    #[allow(clippy::duration_suboptimal_units)]
    fn timeout(&self) -> Option<std::time::Duration> {
        // The longest kind's deadline, plus room to cancel and download.
        Some(Kind::Video.deadline() + std::time::Duration::from_secs(3 * 60))
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let Some(kind) = args
            .get("kind")
            .and_then(Value::as_str)
            .and_then(Kind::parse)
        else {
            return ToolResult::error("kind must be image, video or audio.");
        };
        let Some(pick) = media::pick(kind) else {
            return ToolResult::error(format!(
                "No {} model is chosen, so making {0}s is off. The user can pick one in Settings, Providers, Media.",
                kind.name()
            ));
        };
        let Some(service) = Service::parse(&pick.service) else {
            return ToolResult::error("The chosen media service is unknown.");
        };
        let prompt = args
            .get("prompt")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if prompt.is_empty() {
            return ToolResult::error("Say what to make in prompt.");
        }
        if prompt.chars().count() > LONGEST_PROMPT {
            return ToolResult::error(format!(
                "The prompt is over {LONGEST_PROMPT} characters; shorten it."
            ));
        }
        let extra = args.get("input").filter(|v| v.is_object());
        if extra.is_some_and(|v| v.to_string().len() > 16 * 1024) {
            return ToolResult::error("input is too big.");
        }
        let input = media::input_for(kind, &pick.model, prompt, extra);
        let now = chrono::Local::now();
        let folder = vivianne_ai::paths::viv_home_path(&[
            "agent",
            "media",
            &now.format("%Y-%m-%d").to_string(),
        ]);
        let stem = format!(
            "{}-{}-{}",
            kind.name(),
            now.format("%H%M%S"),
            &uuid::Uuid::new_v4().simple().to_string()[..6]
        );
        match media::generate(service, &pick.model, kind, &input, &folder, &stem).await {
            Ok(saved) => ToolResult::ok(
                saved
                    .iter()
                    .map(|s| format!("Saved {} to {}", s.kind.name(), s.path.display()))
                    .collect::<Vec<_>>()
                    .join("\n")
                    + &format!("\n(made with {} {})", service.name(), pick.model),
            ),
            Err(why) => ToolResult::error(format!(
                "{why} Do not retry unless the user asks; each try may cost credits."
            )),
        }
    }
}
