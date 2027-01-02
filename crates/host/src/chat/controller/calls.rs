//! Live voice calls in the thread: a finished call is kept with it and shown where it happened.

use std::sync::Arc;

use super::Chat;
use crate::chat::calls::{self, Call};
use crate::chat::items::Item;

impl Chat {
    /// Keeps a finished call (as the interface wrote it) with this thread and shows it. Returns it as shown.
    ///
    /// # Errors
    /// The call is not readable, or could not be written.
    pub fn save_call(self: &Arc<Self>, call: &str) -> Result<String, String> {
        let mut call: Call = serde_json::from_str(call).map_err(|e| e.to_string())?;
        let mut state = self.lock();
        call.after_users = state
            .items
            .iter()
            .filter(|item| matches!(item, Item::User(_)))
            .count();
        let shown = calls::save(state.session.thread_id(), call)?;
        let json = serde_json::to_string(&shown).map_err(|e| e.to_string())?;
        self.push(&mut state, Item::Call(shown));
        Ok(json)
    }

    /// After a rewind: the calls that followed the messages that are gone are set aside.
    #[allow(clippy::unused_self)] // a method like its siblings, though the saved calls are keyed by thread
    pub(super) fn set_calls_aside(&self, state: &super::State) {
        let kept = state
            .items
            .iter()
            .filter(|item| matches!(item, Item::User(_)))
            .count();
        calls::set_aside(state.session.thread_id(), kept);
    }
}
