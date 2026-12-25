//! What Vivianne remembers. The person has one memory, which goes with them into every project; each project has its
//! own beside it. Both are kept on this computer, outside the project (`paths`), and a project has none until the
//! person turns it on (`state`).
//!
//! `facts` is the memory itself. Around it: the model's tools (`agent`, `shape`), whether the person really said
//! something (`typed`), what happens before and after a turn (`capture`, `extract`), what micro-apps may do (`apps`),
//! which memories are open (`stores`), and what an older build kept (`old`).

pub mod agent;
pub mod apps;
pub mod capture;
// Its patterns are fixed, and a test compiles them all.
#[allow(clippy::expect_used)]
pub mod defense;
mod extract;
pub mod facts;
mod old;
pub mod paths;
pub mod search;
pub mod shape;
mod state;
mod stores;
// Brought from the old app as they were; these are style lints they were not written against.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]
pub mod temporal;
mod trace;
pub mod typed;

pub use agent::day;
pub use state::{USER_ROOT, configure_extraction, disable, enable, state_snapshot};
pub use stores::{Size, forget_id, purge, size};
