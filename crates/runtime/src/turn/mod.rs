//! What happens inside one turn of the agent: the prompt and its sections, the history it keeps sendable, condensing, and the loop's guards.

pub(crate) mod attempts;
pub(crate) mod compact;
pub(crate) mod condensed;
pub mod context;
pub(crate) mod event;
pub mod history;
pub(crate) mod prompt;
pub(crate) mod repeats;
pub mod sections;
pub mod workspace_context;
pub(crate) mod write_cap;
