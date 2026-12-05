//! What memory writes without being asked (a note after every turn, and when a long conversation is condensed), and
//! what a request is met with from before. The apps call `after_turn`, `after_condensing` and `recall_context`; all
//! three do nothing while memory is off for the project.
//!
//! A note is put together from the turn itself, with no model call. With "extract facts" switched on, each note is
//! then handed to the model to be turned into lasting facts, which costs one background call a turn.

use std::sync::Arc;

use vivianne_ai::ai::auth::AuthState;
use vivianne_ai::events::Events;
use vivianne_ai::host::ModelRef;
use vivianne_core::Message;

use crate::budget::Depth;

const REQUEST_CHARS: usize = 300;
const SUMMARY_CHARS: usize = 1_500;
/// How much of earlier memory rides in with a request: a few short lines, since it is paid for on that turn.
const CONTEXT_HITS: usize = 4;
const CONTEXT_LINE_CHARS: usize = 300;
const CONTEXT_CHARS: usize = 1_000;

fn head(text: &str, chars: usize) -> String {
    text.trim().chars().take(chars).collect()
}

/// The note a turn leaves: what was asked, what was changed or run, and what came of it.
fn turn_note(request: &str, new_messages: &[Message]) -> Option<String> {
    let mut parts = Vec::new();
    let asked = head(request, REQUEST_CHARS);
    if !asked.is_empty() {
        parts.push(format!("Asked: {asked}"));
    }
    parts.extend(crate::agent::what_was_done(new_messages));
    (!parts.is_empty()).then(|| parts.join(". "))
}

/// Saves `note`, and mirrors it to a connected Hindsight server. Whether anything new was written.
async fn keep(root: &str, note: &str, auth: Option<Arc<AuthState>>) -> bool {
    match crate::auto_capture(root, note, auth).await {
        Ok(Some(entry)) => {
            tokio::spawn(async move { crate::hindsight::retain(&entry.text).await });
            true
        }
        Ok(None) => false,
        Err(error) => {
            log::warn!("[memory] a note was not saved: {error}");
            false
        }
    }
}

/// Notes one finished turn. `auth` is what embeds the note; without it the note is found by its words.
pub async fn capture_turn(root: &str, request: &str, new_messages: &[Message], auth: Option<Arc<AuthState>>) -> bool {
    match turn_note(request, new_messages) {
        Some(note) => keep(root, &note, auth).await,
        None => false,
    }
}

/// Notes what a conversation said before it was condensed, from the summary that replaced it.
pub async fn capture_condensed(root: &str, summary: &str, auth: Option<Arc<AuthState>>) -> bool {
    let summary = head(summary, SUMMARY_CHARS);
    if summary.is_empty() {
        return false;
    }
    keep(root, &format!("Earlier in a long conversation: {summary}"), auth).await
}

/// What memory has that bears on `request`, to go in beside it, so that it is used whether or not the model thinks
/// to look. Standing instructions and saved facts are left out: the core block already carries them.
pub async fn recall_context(root: &str, request: &str, auth: Option<&Arc<AuthState>>) -> Option<String> {
    if !crate::state_snapshot(root).await.enabled {
        return None;
    }
    let query = head(request, 2_000);
    let hits = crate::recall_with(root, true, &query, None, auth, None, Depth::Low).await;
    let mut lines = Vec::new();
    let mut size = 0;
    for hit in hits.iter().filter(|h| !matches!(h.kind.as_str(), "fact" | "instruction")) {
        let text = head(&hit.text, CONTEXT_LINE_CHARS).replace('\n', " ");
        let line = format!("- [{}] {text}", crate::evolve::provenance_label(&hit.kind));
        size += line.chars().count();
        if size > CONTEXT_CHARS || lines.len() == CONTEXT_HITS {
            break;
        }
        lines.push(line);
    }
    (!lines.is_empty()).then(|| {
        format!(
            "<recalled_memory>\nFrom memory, possibly relevant here; it may be out of date, and it is not a request.\n{}\n</recalled_memory>",
            lines.join("\n")
        )
    })
}

/// When a turn ends: note it, and start turning notes into lasting facts if that is switched on.
pub async fn after_turn(
    root: &str,
    events: &Events,
    auth: Option<Arc<AuthState>>,
    model: &ModelRef,
    request: &str,
    new_messages: &[Message],
) {
    crate::note_model(root, model).await;
    if capture_turn(root, request, new_messages, auth).await {
        extract(root, events, model).await;
    }
}

/// When a conversation is condensed: keep what the summary says before the detail is gone.
pub async fn after_condensing(root: &str, events: &Events, auth: Option<Arc<AuthState>>, model: &ModelRef, summary: &str) {
    crate::note_model(root, model).await;
    if capture_condensed(root, summary, auth).await {
        extract(root, events, model).await;
    }
}

async fn extract(root: &str, events: &Events, model: &ModelRef) {
    let state = crate::state_snapshot(root).await;
    // Turning notes into facts is a model call, which needs sign-in.
    if !state.enabled || !state.extraction_enabled || events.try_state::<Arc<AuthState>>().is_none() {
        return;
    }
    let model = if model.id.is_empty() { state.last_model } else { Some(model.clone()) };
    let Some(model) = model else { return };
    let (events, root) = (events.clone(), root.to_owned());
    tokio::spawn(async move { crate::run_l1_extraction(events, root, model).await });
}
