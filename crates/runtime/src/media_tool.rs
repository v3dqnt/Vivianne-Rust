//! `generate_media`: the agent makes a picture, a video clip or speech with a hosted model (fal.ai or Higgsfield).
//! It spends the person's credits with that service, so it is not in the lists of tools that run without asking.
//! The files are kept under `~/.viv/agent/media/`, never in the project, and the model is told where they are; the
//! chat shows them from the lines this tool answers with (`Saved image to <path>`).

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_ai::ai::media::{self, Kind, Service};
use vivianne_tools::builtin::{Tool, ToolResult};

#[derive(Debug, Default)]
pub struct GenerateMedia;

pub const NAME: &str = "generate_media";

/// The services that have a key, in the order they are tried.
fn keyed() -> Vec<Service> {
    Service::ALL
        .into_iter()
        .filter(|s| media::key(*s).is_some())
        .collect()
}

#[async_trait]
impl Tool for GenerateMedia {
    fn name(&self) -> &str {
        NAME
    }

    fn definition(&self) -> Option<Value> {
        Some(json!({
            "name": NAME,
            "description": "Make an image, a short video or speech with a hosted model (fal.ai or Higgsfield) and show it in the chat. Costs the user's credits with that service, so only when they ask for media. The file is saved outside the project; copy it in if they want it there.",
            "parameters": {
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["image", "video", "audio"] },
                    "prompt": { "type": "string", "description": "What to make; for audio, the words to speak." },
                    "service": { "type": "string", "enum": ["fal", "higgsfield"], "description": "Leave out to use the first with a key." },
                    "model": { "type": "string", "description": "The service's model id, e.g. fal-ai/flux/schnell, fal-ai/veo3.1/fast, xai/tts/v1. Leave out for a default." },
                    "input": { "type": "object", "description": "More of the model's own inputs, e.g. {\"image_size\": \"landscape_16_9\"} or {\"duration\": \"4s\"}." }
                },
                "required": ["kind", "prompt"]
            }
        }))
    }

    fn timeout(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::from_secs(16 * 60))
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let Some(kind) = args
            .get("kind")
            .and_then(Value::as_str)
            .and_then(Kind::parse)
        else {
            return ToolResult::error("kind must be image, video or audio.");
        };
        let prompt = args
            .get("prompt")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if prompt.is_empty() {
            return ToolResult::error("Say what to make in prompt.");
        }
        let service = match args.get("service").and_then(Value::as_str) {
            Some(name) => match Service::parse(name) {
                Some(s) => s,
                None => return ToolResult::error("service must be fal or higgsfield."),
            },
            None => match keyed().first() {
                Some(s) => *s,
                None => {
                    return ToolResult::error(
                        "No media service has a key. The user can add a fal.ai or Higgsfield key in Settings, Providers, Media.",
                    );
                }
            },
        };
        let model = match args
            .get("model")
            .and_then(Value::as_str)
            .filter(|m| !m.trim().is_empty())
        {
            Some(m) => m.trim().to_owned(),
            None => match service.default_model(kind) {
                Some(m) => m.to_owned(),
                None => {
                    return ToolResult::error(format!(
                        "{} has no default {} model; name one in model.",
                        service.name(),
                        kind.name()
                    ));
                }
            },
        };
        let input = media::input_for(kind, &model, prompt, args.get("input"));
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        let folder = vivianne_ai::paths::viv_home_path(&["agent", "media", &day]);
        let stem = format!("{}-{}", kind.name(), chrono::Local::now().format("%H%M%S"));
        match media::generate(service, &model, &input, &folder, &stem).await {
            Ok(saved) => ToolResult::ok(
                saved
                    .iter()
                    .map(|s| format!("Saved {} to {}", s.kind.name(), s.path.display()))
                    .collect::<Vec<_>>()
                    .join("\n")
                    + &format!("\n(made with {} {model})", service.name()),
            ),
            Err(why) => ToolResult::error(why),
        }
    }
}
