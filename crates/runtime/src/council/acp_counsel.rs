//! A council seat that is a coding agent run over the Agent Client Protocol, instead of a bare API call. It gets the
//! same system text and messages as every other member, flattened into one prompt (ACP has no notion of our
//! `Message` history), and runs read-only: nothing it does changes the project, it only reviews and answers.

use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use vivianne_core::{Message, Role};

use crate::advisor::Counsel;
use crate::orchestration::{CodingAgents, CodingJob};

/// Turns a shared system text and a message history into one prompt, the way a transcript reads.
fn flatten(system: Option<String>, messages: Vec<Message>) -> String {
    let mut out = String::new();
    if let Some(system) = system {
        out.push_str(&system);
        out.push_str("\n\n");
    }
    for message in messages {
        let role = match message.role {
            Role::User => "User",
            Role::Assistant => "Assistant",
            Role::System => "System",
            Role::Tool => "Tool",
        };
        out.push_str(role);
        out.push_str(": ");
        out.push_str(&message.text);
        out.push('\n');
    }
    out
}

#[derive(Clone)]
#[allow(missing_debug_implementations)]
pub struct AcpCounsel {
    pub agent: String,
    pub folder: PathBuf,
    pub agents: Arc<dyn CodingAgents>,
}

#[async_trait::async_trait]
impl Counsel for AcpCounsel {
    async fn answer(
        &self,
        system: Option<String>,
        messages: Vec<Message>,
    ) -> Result<String, String> {
        let job = CodingJob {
            agent: self.agent.clone(),
            folder: self.folder.clone(),
            prompt: flatten(system, messages),
            read_only: true,
        };
        let (events, mut asked) = mpsc::unbounded_channel();
        // Nobody is there to be asked, and a question left open would hold the review up to its deadline: it is a no.
        tokio::spawn(async move {
            while let Some(event) = asked.recv().await {
                if let vivianne_providers::acp::AcpEvent::Permission(request) = event {
                    request.answer(false);
                }
            }
        });
        let cancel = CancellationToken::new();
        // A deadline drops this call; the coding agent must not go on running and spending after that.
        let _stop_on_drop = cancel.clone().drop_guard();
        let thread = format!("council-review-{}", uuid::Uuid::new_v4().simple());
        let end = self.agents.run(&thread, &job, &events, &cancel).await?;
        match end.outcome {
            vivianne_providers::acp::Outcome::Finished => Ok(end.reply),
            vivianne_providers::acp::Outcome::Stopped => {
                Err("the review was stopped before it finished".to_owned())
            }
            vivianne_providers::acp::Outcome::Failed(why) => Err(why),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_text_and_every_message_land_in_one_transcript_in_order() {
        let text = flatten(
            Some("SYSTEM".into()),
            vec![
                Message::new(Role::User, "pick a database"),
                Message::new(Role::Assistant, "looking into it"),
            ],
        );
        assert_eq!(
            text,
            "SYSTEM\n\nUser: pick a database\nAssistant: looking into it\n"
        );
    }
}
