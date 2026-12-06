//! What the app around a conversation asks of it: its name and folder, a line to say in it, and a message that must
//! start a turn of its own.

use std::path::Path;
use std::sync::Arc;

use tokio::sync::oneshot;

use super::{Chat, Message, State};
use crate::chat::items::{self, Item};
use crate::chat::text::saved_title;

const NEW_THREAD_TITLE: &str = "New thread";

impl Chat {
    /// The folder this conversation works in.
    #[must_use]
    pub fn workspace(&self) -> &Path {
        &self.workspace
    }

    /// Nothing has been said in it.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lock().items.is_empty()
    }

    /// The thread's name as a list shows it: the given one, or its first message.
    #[must_use]
    pub fn title(&self) -> String {
        let state = self.lock();
        if let Some((title, _)) = &state.title {
            return saved_title(title);
        }
        state
            .items
            .iter()
            .find_map(|item| match item {
                Item::User(text) => Some(saved_title(text)),
                _ => None,
            })
            .unwrap_or_else(|| NEW_THREAD_TITLE.to_owned())
    }

    /// A line from the app, in the transcript.
    pub fn note(&self, text: &str) {
        let mut state = self.lock();
        self.push(&mut state, Item::Notice(text.to_owned()));
    }

    /// Sends a message only if the thread is idle, so it is never steered into other work, and gives back what the
    /// turn it starts answers. `None` while the thread is busy.
    #[must_use]
    pub fn send_when_idle(self: &Arc<Self>, message: Message) -> Option<oneshot::Receiver<String>> {
        let mut state = self.lock();
        if state.running {
            return None;
        }
        let (tell, reply) = oneshot::channel();
        match self.prepare(&mut state, &message) {
            Some(run) => {
                state.waiting.push(tell);
                self.start(state, run);
            }
            // Nothing started, and the transcript says why: there is no reply to wait for.
            None => {
                let _ = tell.send(String::new());
            }
        }
        Some(reply)
    }

    /// Tells whoever waits for this turn what it answered.
    pub(super) fn release(state: &mut State) {
        if state.waiting.is_empty() {
            return;
        }
        let reply = items::last_reply(&state.items)
            .unwrap_or_default()
            .to_owned();
        for waiting in state.waiting.drain(..) {
            let _ = waiting.send(reply.clone());
        }
    }
}
