//! The memories a person's devices share: what this one did, waiting to be sent, and the account's copy taking its
//! place. Whoever has the connection calls these; nothing here reaches the network. A project's own memory is not
//! shared itself: what it holds is told to the memory of all projects, which is.

use serde_json::Value;

pub use crate::facts::List;
use crate::state::{CODE_ROOT, USER_ROOT};
use crate::stores;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The person's, for their bot.
    Life,
    /// Of all projects, for coding agents.
    Code,
}

impl Part {
    pub const ALL: [Self; 2] = [Self::Life, Self::Code];

    /// What the service calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Life => "life",
            Self::Code => "code",
        }
    }

    /// Where this device keeps it.
    #[must_use]
    pub fn root(self) -> &'static str {
        match self {
            Self::Life => USER_ROOT,
            Self::Code => CODE_ROOT,
        }
    }
}

/// From now on what is done to it is written down to be sent, beginning with all it holds.
///
/// # Errors
/// It could not be written.
pub async fn join(part: Part) -> Result<(), String> {
    stores::with(part.root(), crate::facts::Memory::join).await
}

/// The list to send next.
///
/// # Errors
/// It could not be read.
pub async fn next(part: Part) -> Result<Option<List>, String> {
    stores::with(part.root(), crate::facts::Memory::next_list).await
}

/// The service did `list` and said `replies`; none when it will never take it.
///
/// # Errors
/// It could not be written.
pub async fn sent(part: Part, list: List, replies: Vec<Value>) -> Result<(), String> {
    stores::with(part.root(), move |m| m.sent(&list, &replies)).await
}

/// The account's revision this device holds.
///
/// # Errors
/// It could not be read.
pub async fn held(part: Part) -> Result<u64, String> {
    stores::with(part.root(), crate::facts::Memory::joined_at).await
}

/// Takes the account's copy, which is at `rev`. What was forgotten on another device goes from everywhere on this
/// one. `false` when something was done here meanwhile, or the account lacks something this device knows.
///
/// # Errors
/// It is no memory, or could not be written.
pub async fn take(part: Part, packed: Vec<u8>, rev: u64) -> Result<bool, String> {
    let Some(gone) = stores::with_mut(part.root(), move |m| m.take_over(&packed, rev)).await?
    else {
        return Ok(false);
    };
    for one in gone {
        stores::everywhere(part.root(), &one).await;
    }
    Ok(true)
}
