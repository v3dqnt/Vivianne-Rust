//! Who started a conversation, the work it came from, and how that stands. Kept in the saved thread itself; a thread
//! saved before this was the person's own.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum By {
    #[default]
    You,
    /// Their Superbot, asked from the phone.
    SuperbotPhone,
    /// Their Superbot, asked on this computer.
    SuperbotHere,
    Automation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PullState {
    Open,
    Merged,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pull {
    pub number: u64,
    pub state: PullState,
}

/// How work the Superbot handed over on this computer stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stands {
    #[default]
    Going,
    Done,
    Failed,
    Stopped,
}

/// Work the Superbot handed over on this computer, kept in the thread it is done in.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Handed {
    /// The Superbot conversation that asked, which hears how it ends.
    pub asker: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
    #[serde(default)]
    pub stands: Stands,
    /// The last words of the work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// It ended and the person has not looked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh: bool,
    /// What the conversation that asked has still to be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Origin {
    #[serde(default)]
    pub by: By,
    /// The job or piece of work it was started for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    /// The pull request it made or worked on, as last looked at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<Pull>,
    /// Its last run failed and nobody has looked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// A conversation with their Superbot: in no project, and only ever answered by the Superbot.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bot: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handed: Option<Handed>,
}

impl Origin {
    #[must_use]
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// The origin of a thread answered by `model` of `provider`. The phone saves its conversations as Sarvam's with no
    /// model, and does not keep the mark, so that is one too.
    #[must_use]
    pub fn read(mut self, provider: &str, model: &str) -> Self {
        self.bot |= provider == "sarvam" && model.is_empty();
        self
    }
}
