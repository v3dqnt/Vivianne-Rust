//! A job from the person's phone going on in this conversation, shown as it happens. The worker (`crate::work`) runs it
//! with a session of its own; this conversation only draws it, and passes on what the person clicks here.

use std::sync::Arc;

use tokio::sync::mpsc::UnboundedSender;
use vivianne_runtime::AgentEvent;
use vivianne_runtime::store::SavedThread;

use super::{Chat, ChatUpdate, State};
use crate::chat::items::{self, Change, Item};

/// What the person did at this computer while the phone's job runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Here {
    Answer(String, bool),
    Stop,
}

impl Chat {
    /// The phone said `text` here. `false`, and nothing is shown, while a reply is under way.
    pub(crate) fn phone_begins(&self, text: &str, here: UnboundedSender<Here>) -> bool {
        let mut state = self.lock();
        if state.running {
            return false;
        }
        state.running = true;
        state.run += 1;
        state.phone = Some(here);
        self.push(&mut state, Item::User(text.to_owned()));
        self.tell(ChatUpdate::Running(true));
        true
    }

    pub(crate) fn phone_hears(&self, event: &AgentEvent) {
        let mut state = self.lock();
        if state.phone.is_none() {
            return;
        }
        match items::apply(&mut state.items, event) {
            Change::Nothing => {}
            Change::Appended => {
                if let Some(item) = state.items.last() {
                    self.tell(ChatUpdate::Appended(item.clone()));
                }
            }
            Change::Updated(index) => self.tell_updates(&state.items, &mut vec![index]),
        }
    }

    /// A question of the job was answered, here or on the phone.
    pub(crate) fn phone_answered(&self, id: &str, allow: bool) {
        self.show_answer(&mut self.lock(), id, allow);
    }

    /// The job is over. `saved` is the conversation as it is now. `false`: something else was said here in the same
    /// moment, and it is not taken.
    pub(crate) fn phone_ends(self: &Arc<Self>, saved: Option<SavedThread>) -> bool {
        let mut state = self.lock();
        if state.phone.take().is_some() {
            state.running = false;
            self.settle_rows(&mut state);
            self.tell(ChatUpdate::Running(false));
        }
        drop(state);
        saved.is_none_or(|saved| self.restore(saved))
    }

    /// Goes on with what the person wrote here while the job ran. Called when the conversation is on disk.
    pub(crate) fn after_phone(self: &Arc<Self>) {
        self.send_queued();
    }

    /// Tells the job what the person did here. `false` when no job of the phone's runs in this conversation.
    pub(super) fn tell_phone(state: &State, what: Here) -> bool {
        state.phone.as_ref().is_some_and(|to| to.send(what).is_ok())
    }

    pub(super) fn show_answer(&self, state: &mut State, id: &str, allow: bool) {
        if let Some(index) = items::answer_approval(&mut state.items, id, allow) {
            let item = state.items[index].clone();
            self.tell(ChatUpdate::Updated { index, item });
        }
    }
}
