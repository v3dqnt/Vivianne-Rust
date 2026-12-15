//! Part of `controller.rs`.

use super::{ChangesSummary, Controls, Figures, Item, Note, PathBuf, Serialize, SignIn, Thinking};

/// How much of a sent message the thread took. The rest stays in the message box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Taken {
    /// A run started with the words, the quotes and the files.
    All,
    /// A run that is going was told the words. Quotes and files wait for the next message.
    Words,
    /// Nothing started: there was nothing to say, or it was refused.
    Nothing,
}

/// What changed, in the order it changed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ChatUpdate {
    /// The whole transcript, replaced.
    Reset(Vec<Item>),
    Appended(Item),
    Updated {
        index: usize,
        item: Item,
    },
    Running(bool),
    /// The model did not answer and is being asked again: which try, of how many. `None` once it is heard from.
    Retry(Option<(u32, u32)>),
    Title(String),
    /// What the newest run changed, per file, and whether it can be undone.
    Changes {
        undoable: bool,
        summary: Option<ChangesSummary>,
    },
    /// The person clicked a notification: bring the window forward.
    Front,
    /// Something to say on the desktop.
    Notify(Note),
    /// Words for the clipboard.
    Copy(String),
    /// Words for the message box, for the person to send or change.
    Draft(String),
    /// What the thread is set to.
    Controls(Controls),
    /// The numbers and names beside the message box.
    Figures(Figures),
    /// Which model answers from the next message on.
    Model {
        provider: String,
        model: String,
    },
    /// A coding agent has to be signed in with its command.
    SignIn(SignIn),
}

/// What the person sends.
#[derive(Debug, Clone)]
pub struct Message {
    pub text: String,
    /// Passages quoted from earlier in the conversation.
    pub quotes: Vec<String>,
    pub attachments: Vec<PathBuf>,
    pub thinking: Thinking,
}

impl Message {
    /// A message that is only its words.
    #[must_use]
    pub fn words(text: &str, thinking: Thinking) -> Self {
        Self {
            text: text.to_owned(),
            quotes: Vec::new(),
            attachments: Vec::new(),
            thinking,
        }
    }
}
