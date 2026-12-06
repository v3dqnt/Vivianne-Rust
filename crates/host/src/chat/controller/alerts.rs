//! Saying something on the desktop while the window is not in front, and taking the answer. Showing it is the
//! interface's, since only it knows how to come forward when the notification is clicked.

use std::sync::Arc;

use super::{Chat, ChatUpdate, Message, State};
use crate::notify::{self, Choice, Note, Quick};

impl Chat {
    /// Whether the window is in front. Nothing is notified while it is, unless [`notify::behind`] sees otherwise.
    pub fn set_focused(&self, focused: bool) {
        self.lock().focused = focused;
    }

    /// Something waiting on the person while they are elsewhere.
    pub(super) fn ask_outside(&self, state: &State, id: &str, title: &str) {
        if !state.focused || notify::behind() {
            self.tell(ChatUpdate::Notify(Note {
                tag: id.to_owned(),
                title: "Vivianne needs your approval".to_owned(),
                body: title.to_owned(),
                quick: Quick::ApproveReject,
            }));
        }
    }

    /// A finished reply, when the window is not in front and the person asked for it (`notifications.enabled` in
    /// settings.json; off by default).
    pub(super) fn say_outside(self: &Arc<Self>) {
        let body = {
            let state = self.lock();
            if state.focused && !notify::behind() {
                return;
            }
            let Some(history) = state.session.history() else {
                return;
            };
            notify::last_reply(history)
        };
        let chat = self.clone();
        self.runtime.spawn(async move {
            let settings = vivianne_ai::host::read_settings_json().await;
            if settings["notifications"]["enabled"].as_bool() == Some(true) {
                chat.tell(ChatUpdate::Notify(Note {
                    tag: uuid::Uuid::new_v4().to_string(),
                    title: "Vivianne".to_owned(),
                    body,
                    quick: Quick::Reply,
                }));
            }
        });
    }

    /// What the person chose on a notification. Coming forward, where the choice asks for it, is the interface's.
    pub fn chosen(self: &Arc<Self>, tag: &str, choice: Choice) {
        match choice {
            Choice::Approve => {
                self.answer(tag, true);
            }
            Choice::Reject => {
                self.answer(tag, false);
            }
            Choice::Reply(text) => {
                self.tell(ChatUpdate::Front);
                let thinking = self.lock().thinking;
                self.send(Message::words(&text, thinking));
            }
            Choice::Open => self.tell(ChatUpdate::Front),
        }
    }
}
