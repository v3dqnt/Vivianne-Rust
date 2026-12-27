//! A message that is not the person's: what work they handed over came to. The model reads it as data.

use vivianne_core::context::ContextSource;
use vivianne_core::{Message, Thinking};

use super::{Run, Session};

impl Session {
    /// Starts a turn with `text` marked as from the app, so nothing takes it for something the person typed.
    pub(crate) fn send_data(&mut self, text: String, thinking: Thinking) -> Option<Run> {
        self.from = Some(ContextSource::Reminder);
        let run = self.send_with(text, Vec::new(), thinking);
        self.from = None;
        run
    }

    /// The conversations the person mentioned, read in. Words from elsewhere mention none.
    pub(super) fn mentions(&self, text: String) -> (String, Option<Message>) {
        if self.from.is_some() {
            return (text, None);
        }
        match vivianne_runtime::thread_refs::prepare_message(
            &self.thread,
            &self.folder.display().to_string(),
            &text,
            None,
        ) {
            Ok(prepared) => prepared,
            Err(why) => (
                format!("{text}\n\n(The conversation mentioned above could not be read: {why})"),
                None,
            ),
        }
    }
}
