//! Who is told when the older part of a conversation is condensed: what leaves it is still worth learning from.

use std::sync::Arc;

use vivianne_core::Message;

type Tell = dyn Fn(&[Message], &str) + Send + Sync;

/// Called with the messages that left the conversation and the summary that stands for them. It is called on the
/// agent's own task, so anything slow belongs on a task of its own.
#[derive(Clone)]
pub struct Condensed(Arc<Tell>);

impl Condensed {
    pub fn new(tell: impl Fn(&[Message], &str) + Send + Sync + 'static) -> Self {
        Self(Arc::new(tell))
    }

    pub(crate) fn tell(&self, dropped: &[Message], summary: &str) {
        (self.0)(dropped, summary);
    }
}

impl std::fmt::Debug for Condensed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Condensed")
    }
}
