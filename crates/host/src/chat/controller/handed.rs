//! Work the person's computers did, told to the conversation that asked for it: never as the person's words.

use std::sync::Arc;

use vivianne_core::context::ContextSource;
use vivianne_core::{Message, Role};

use super::Chat;
use crate::chat::items::Item;

const MARK: &str = "<outside source=\"their computers\">";

pub(crate) fn is_from_computers(message: &Message) -> bool {
    message.role == Role::User
        && message.context == Some(ContextSource::Reminder)
        && message.text.starts_with(MARK)
}

/// The line the person sees: the first one inside the mark.
pub(crate) fn note_of(text: &str) -> String {
    let inside = text.strip_prefix(MARK).unwrap_or(text).trim_start();
    let line = inside.lines().next().unwrap_or_default();
    format!("From your computers: {}", line.replace("&lt;", "<"))
}

impl Chat {
    /// Tells the conversation what came of work and lets the model answer. `false` while a turn is under way or when
    /// nothing could be started: try again.
    pub(crate) fn hears(self: &Arc<Self>, text: &str) -> bool {
        let mut state = self.lock();
        if state.running {
            return false;
        }
        let thinking = state.thinking;
        let Some(run) = state.session.send_data(text.to_owned(), thinking) else {
            return false;
        };
        self.push(&mut state, Item::Notice(note_of(text)));
        self.start(state, run);
        true
    }
}
