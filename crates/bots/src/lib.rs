//! Always-on bots: who they are, when they speak, and what waits for the person. See the README.

pub mod bot;
pub mod curious;
pub mod ledger;
pub mod needs_you;
pub mod pacing;
pub mod prompt;
pub mod watch;

pub use bot::Bot;
pub use curious::Curious;
pub use ledger::Ledger;
pub use needs_you::{Needs, Waiting};
pub use watch::{Change, Check};
