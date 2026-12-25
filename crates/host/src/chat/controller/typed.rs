//! What the person says themselves, for memory to hear.

use std::sync::Arc;

use super::{Chat, Message, Taken};

impl Chat {
    /// Sends what the person typed. Memory hears it: only their own words are kept as said by them, which a message
    /// from a schedule, another conversation or an attached file is not.
    pub fn send_typed(self: &Arc<Self>, message: Message) -> Taken {
        self.heard(&message.text);
        self.send(message)
    }

    fn heard(&self, text: &str) {
        vivianne_memory::typed::heard(&self.workspace.display().to_string(), text);
    }

    /// What the person chose or typed in answer to a question.
    pub(super) fn heard_answer(&self, answer: &vivianne_interaction::Answer) {
        for item in &answer.answers {
            for said in item.selected.iter().chain(&item.custom) {
                self.heard(said);
            }
        }
    }
}
