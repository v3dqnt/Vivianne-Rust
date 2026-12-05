//! The project's memory around a chat: what it already has on a request goes in beside it, and the turn is noted
//! when it ends, as is what a long conversation said before it was condensed. All of it does nothing while memory is
//! off for the project.

use std::sync::Arc;

use vivianne_ai::ai::auth::AuthState;
use vivianne_ai::events::Events;
use vivianne_ai::host::ModelRef;
use vivianne_core::context::ContextSource;
use vivianne_core::Message;
use vivianne_memory::capture;
use vivianne_runtime::Condensed;
use vivianne_runtime::history::without_desktop_content;

/// What embeds a memory and finds one by meaning. Without the services (or before sign-in is ready) memory is
/// searched by its words.
fn auth() -> Option<Arc<AuthState>> {
    let state = crate::services::get()?.events.try_state::<Arc<AuthState>>()?;
    Some((*state).clone())
}

fn events() -> Events {
    crate::services::get().map_or_else(Events::new, |services| services.events.clone())
}

/// Adds what earlier memory has on `request`, as context the person does not see. It is not added twice.
pub(super) async fn recall_into(history: &mut Vec<Message>, folder: &str, request: &str) {
    let Some(found) = capture::recall_context(folder, request, auth().as_ref()).await else {
        return;
    };
    let known = history
        .iter()
        .any(|m| m.context == Some(ContextSource::Memory) && m.text == found);
    if !known {
        history.push(Message::context(found, ContextSource::Memory));
    }
}

/// What a coding agent is told from memory with a request: the standing facts, and what bears on this one.
pub(super) async fn for_agent(folder: &str, request: &str) -> Option<String> {
    let standing = vivianne_memory::agent::core_block(folder).await;
    let found = capture::recall_context(folder, request, auth().as_ref()).await;
    let told: Vec<String> = [standing, found].into_iter().flatten().collect();
    (!told.is_empty()).then(|| told.join("\n\n"))
}

/// Notes a finished turn.
pub(super) async fn after_turn(folder: &str, model: &ModelRef, request: &str, new: &[Message]) {
    // What the desktop showed is not noted in memory.
    let new = without_desktop_content(new);
    capture::after_turn(folder, &events(), auth(), model, request, &new).await;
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
        });
    })
}
