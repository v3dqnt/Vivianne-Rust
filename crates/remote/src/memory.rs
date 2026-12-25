//! The project's memory for the agents run without a window: `viv`, `viv acp` and a machine's server. Nothing
//! happens while it is off for the project. A micro-app's session has none: what memory holds is the person's, and an app
//! reaches a project's through its own calls ([`crate::apps`]) if it was granted that.

use std::path::Path;

use vivianne_ai::events::Events;
use vivianne_ai::host::ModelRef;
use vivianne_core::context::ContextSource as Source;
use vivianne_core::{Message, Role};
use vivianne_memory::capture;
use vivianne_runtime::history::{since_request, without_desktop_content};
use vivianne_runtime::{Agent, Condensed, ContextSource};
use vivianne_tools::Toolbox;

/// One project's memory, as one of these agents sees it.
#[derive(Debug, Clone)]
pub struct ProjectMemory {
    folder: String,
    model: ModelRef,
}

impl ProjectMemory {
    #[must_use]
    pub fn new(folder: &Path, provider: &str, model: &str) -> Self {
        Self {
            folder: folder.display().to_string(),
            model: ModelRef {
                id: model.to_owned(),
                name: model.to_owned(),
                provider: provider.to_owned(),
                ..ModelRef::default()
            },
        }
    }

    /// Gives the toolbox the memory tools.
    pub fn equip(&self, tools: &mut Toolbox) {
        vivianne_memory::agent::add_tools(tools, &self.folder);
    }

    /// The standing facts in every prompt, and a note of what condensing a conversation takes out of it.
    #[must_use]
    pub fn attach(&self, agent: Agent) -> Agent {
        let (folder, condensing) = (self.folder.clone(), self.clone());
        agent
            .with_context(ContextSource::new(move || {
                let folder = folder.clone();
                Box::pin(async move { vivianne_memory::agent::core_block(&folder).await })
            }))
            .with_condensed(Condensed::new(move |dropped, summary| {
                // A summary of what the desktop showed would be keeping it.
                if without_desktop_content(dropped) != dropped {
                    return;
                }
                let (memory, summary) = (condensing.clone(), summary.to_owned());
                tokio::spawn(async move {
                    capture::after_condensing(
                        &memory.folder,
                        &Events::new(),
                        &memory.model,
                        &summary,
                    )
                    .await;
                });
            }))
    }

    /// The person typed this.
    pub fn heard(&self, text: &str) {
        vivianne_memory::typed::heard(&self.folder, text);
    }

    /// Before a run: adds what earlier memory has on the request last typed, as context. Gives that request back.
    pub async fn bring(&self, history: &mut Vec<Message>, thread: &str) -> String {
        let request = history
            .iter()
            .rev()
            .find(|m| m.role == Role::User && m.is_typed())
            .map(|m| m.text.clone())
            .unwrap_or_default();
        self.heard(&request);
        if let Some(found) =
            capture::recall_context(&self.folder, Some(thread), history, &request).await
        {
            history.push(Message::context(found, Source::Memory));
        }
        request
    }

    /// After a run: notes the turn.
    pub async fn note(&self, history: &[Message], thread: &str, request: &str) {
        let new = without_desktop_content(since_request(history, request));
        capture::after_turn(
            &self.folder,
            &Events::new(),
            &self.model,
            Some(thread),
            request,
            &new,
        )
        .await;
    }
}
