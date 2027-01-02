//! The chosen model as the eyes of `desktop` work: asked one question about one picture at a time. The picture is made
//! for the request, sent to that model's provider, and kept nowhere.

use std::sync::Arc;

use base64::Engine;
use futures::StreamExt;
use vivianne_core::{Message, Role, Thinking};
use vivianne_providers::{ChatEvent, ChatRequest, ImagePart, Provider};
use vivianne_tools::screen::{Eyes, Shot};

/// A provider and model that can read pictures. `look` blocks, so call it from a thread that may block (not an async
/// worker): it runs the request on `runtime`.
#[allow(missing_debug_implementations)] // holds a `dyn Provider`, which has no Debug
pub struct ProviderEyes {
    provider: Arc<dyn Provider>,
    model: String,
    runtime: tokio::runtime::Handle,
}

impl ProviderEyes {
    #[must_use]
    pub fn new(
        provider: Arc<dyn Provider>,
        model: String,
        runtime: tokio::runtime::Handle,
    ) -> Self {
        Self {
            provider,
            model,
            runtime,
        }
    }

    /// The model the person chose, if one is set up.
    #[must_use]
    pub fn chosen(runtime: tokio::runtime::Handle) -> Option<Self> {
        let provider = vivianne_providers::env::provider().ok()?;
        let model = vivianne_providers::env::model().ok()?;
        Some(Self::new(provider, model, runtime))
    }
}

/// The request for one look: the prompt, and the picture beside it.
fn request(model: &str, prompt: &str, shot: &Shot) -> ChatRequest {
    ChatRequest {
        model: model.to_owned(),
        system: None,
        messages: vec![Message::new(Role::User, prompt)],
        tools: Vec::new(),
        thinking: Thinking::Off,
        images: vec![ImagePart {
            message: 0,
            media_type: shot.media_type.clone(),
            base64: base64::engine::general_purpose::STANDARD.encode(&shot.bytes),
            label: format!("The screen, {}x{}.", shot.width, shot.height),
        }],
    }
}

impl Eyes for ProviderEyes {
    fn look(&mut self, prompt: &str, shot: &Shot) -> Result<String, String> {
        let request = request(&self.model, prompt, shot);
        let provider = self.provider.clone();
        self.runtime.block_on(async move {
            let mut stream = provider.stream(&request).await.map_err(|e| e.to_string())?;
            let mut reply = String::new();
            while let Some(event) = stream.next().await {
                match event.map_err(|e| e.to_string())? {
                    ChatEvent::Text(text) => reply.push_str(&text),
                    ChatEvent::Done => break,
                    _ => {}
                }
            }
            Ok(reply)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_rides_beside_the_prompt_and_is_labelled_with_its_size() {
        let shot = Shot {
            width: 640,
            height: 360,
            media_type: "image/jpeg".into(),
            bytes: vec![0xFF, 0xD8, 0xFF],
        };
        let request = request("m", "click save", &shot);
        assert_eq!(request.messages.len(), 1);
        assert_eq!(request.messages[0].text, "click save");
        assert!(request.tools.is_empty());
        let image = &request.images[0];
        assert_eq!(
            (image.message, image.media_type.as_str()),
            (0, "image/jpeg")
        );
        assert_eq!(image.base64, "/9j/");
        assert_eq!(image.label, "The screen, 640x360.");
    }
}
