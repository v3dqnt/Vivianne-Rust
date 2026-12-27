//! A policy of the caller's own for an agent whose tools the modes know nothing of (the Superbot chat, whose tools are
//! the person's apps): what runs, what asks and what is refused. It takes the place of the mode's rules, so such an
//! agent is given no file, shell or browser tool.

use vivianne_core::{Message, Mode, ToolCall};

/// What is to happen with a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Judged {
    Run,
    /// The person is asked, and a yes never stands for another call.
    Ask,
    /// Like `Ask`, and the card says these words instead of the call.
    AskAbout(String),
    /// Not run; the words go to the model.
    Refuse(String),
}

pub trait Gate: Send + Sync + std::fmt::Debug {
    /// A run begins over this conversation.
    fn begin(&self, history: &[Message]);
    /// Called inside the caller's scope, so it may ask which conversation this is ([`crate::orchestration::caller`]).
    fn judge(&self, call: &ToolCall, mode: Mode) -> Judged;
}
