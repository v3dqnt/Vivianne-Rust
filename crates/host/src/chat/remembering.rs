//! The project's memory around a chat: what it already has on a request goes in beside it, and the turn is noted
//! when it ends, as is what a long conversation said before it was condensed. All of it does nothing while memory is
//! off for the project.

use std::sync::Arc;

use vivianne_ai::ai::auth::AuthState;
use vivianne_ai::events::Events;
use vivianne_ai::host::ModelRef;
use vivianne_core::Message;
use vivianne_core::context::ContextSource;
use vivianne_memory::capture;
use vivianne_runtime::AgentEvent;
use vivianne_runtime::Condensed;
use vivianne_runtime::history::without_desktop_content;
use vivianne_runtime::mentions;

/// What embeds a memory and finds one by meaning. Without the services (or before sign-in is ready) memory is
/// searched by its words.
fn auth() -> Option<Arc<AuthState>> {
    let state = crate::services::get()?
        .events
        .try_state::<Arc<AuthState>>()?;
    Some((*state).clone())
}

fn events() -> Events {
    crate::services::get().map_or_else(Events::new, |services| services.events.clone())
}

/// Adds what earlier memory has on the request that the conversation does not, as context for the model, and tells the
/// person it was fetched: a row in the transcript, so memory at work is never out of sight.
pub(super) async fn recall_into(
    history: &mut Vec<Message>,
    folder: &str,
    thread: &str,
    request: &str,
    events: &tokio::sync::mpsc::UnboundedSender<AgentEvent>,
) {
    let mut blocks = Vec::new();
    if let Some(found) =
        capture::recall_context(folder, Some(thread), history, request, auth().as_ref()).await
    {
        blocks.push(found);
    }
    blocks.extend(named_topics(folder, request).await);
    for block in blocks {
        let id = format!("{}{}", super::items::MEMORY, history.len());
        let _ = events.send(AgentEvent::ToolStart {
            id: id.clone(),
            name: super::items::MEMORY_ROW.to_owned(),
            args: serde_json::json!({}),
        });
        let _ = events.send(AgentEvent::ToolEnd {
            id,
            name: super::items::MEMORY_ROW.to_owned(),
            output: block.clone(),
            is_error: false,
            details: None,
            args: None,
        });
        history.push(Message::context(block, ContextSource::Memory));
    }
}

/// What memory holds on each topic the message names with `/mem:`, fetched before the model is asked anything.
async fn named_topics(folder: &str, request: &str) -> Vec<String> {
    let auth = auth();
    let mut blocks = Vec::new();
    for topic in mentions::memory_topics(request) {
        blocks.extend(capture::recall_topic(folder, &topic, auth.as_ref()).await);
    }
    blocks
}

/// What a coding agent has been told from memory. It keeps its own conversation, so nothing is said to it twice.
#[derive(Debug, Default)]
pub(super) struct Told {
    thread: String,
    standing: Option<String>,
    recalled: Vec<Message>,
}

/// What a coding agent is told from memory with a request: the standing facts when they changed, and what is new
/// that bears on this one.
pub(super) async fn for_agent(
    folder: &str,
    thread: &str,
    request: &str,
    told: &tokio::sync::Mutex<Told>,
) -> Option<String> {
    let mut told = told.lock().await;
    if told.thread != thread {
        *told = Told {
            thread: thread.to_owned(),
            ..Told::default()
        };
    }
    let standing = vivianne_memory::agent::core_block(folder).await;
    let changed = (standing != told.standing)
        .then(|| standing.clone())
        .flatten();
    told.standing = standing;
    let found = capture::recall_context(
        folder,
        Some(thread),
        &told.recalled,
        request,
        auth().as_ref(),
    )
    .await;
    if let Some(found) = &found {
        told.recalled
            .push(Message::context(found.clone(), ContextSource::Memory));
    }
    let named = named_topics(folder, request).await;
    for block in &named {
        told.recalled
            .push(Message::context(block.clone(), ContextSource::Memory));
    }
    let found = [found.into_iter().collect::<Vec<_>>(), named]
        .concat()
        .join(
            "

",
        );
    let found = (!found.is_empty()).then_some(found);
    let say: Vec<String> = [changed, found].into_iter().flatten().collect();
    (!say.is_empty()).then(|| say.join("\n\n"))
}

/// Notes a finished turn.
pub(super) async fn after_turn(
    folder: &str,
    model: &ModelRef,
    thread: &str,
    request: &str,
    new: &[Message],
) {
    // What the desktop showed is not noted in memory.
    let new = without_desktop_content(new);
    capture::after_turn(
        folder,
        &events(),
        auth(),
        model,
        Some(thread),
        request,
        &new,
    )
    .await;
}

/// For the agent loop: keeps what is about to be condensed away.
pub(super) fn when_condensed(folder: String, model: ModelRef) -> Condensed {
    Condensed::new(move |dropped, summary| {
        // A summary of what the desktop showed would be keeping it.
        if without_desktop_content(dropped) != dropped {
            return;
        }
        let (folder, model, summary) = (folder.clone(), model.clone(), summary.to_owned());
        tokio::spawn(async move {
            capture::after_condensing(&folder, &events(), auth(), &model, &summary).await;
            // The notes are written, and the mistakes of the conversation are in the ledger: the next quiet moment may look.
            crate::tuning::nudge();
        });
    })
}

/// Takes back a memory the agent wrote in this project, by the id its row carries. Gives back what it said.
pub async fn forget_memory(folder: &str, id: &str) -> Result<String, String> {
    vivianne_memory::forget_id(folder, id).await
}
