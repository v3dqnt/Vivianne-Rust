//! What Vivianne remembers. The person has one memory, which only their own bot reads; each project has its own, and
//! what is known of all projects is kept together as well, so that work in one can lean on another. They are kept on
//! this computer, outside the projects (`paths`), and in the person's account when they sync (`sync`). A project
//! remembers nothing until the person turns it on (`state`).
//!
//! The memory itself is `vivianne-facts`. Around it: the model's tools (`agent`), whether the person really said
//! something (`typed`), what happens before and after a turn (`capture`, `extract`), which project a folder is
//! (`project`), what micro-apps may do (`apps`), which memories are open (`stores`), and what an older build kept
//! (`old`).

pub mod agent;
pub mod apps;
pub mod capture;
mod extract;
mod old;
pub mod paths;
mod project;
pub mod search;
mod state;
mod stores;
pub mod sync;
mod trace;
pub mod typed;

pub use agent::day;
pub use state::{USER_ROOT, configure_extraction, disable, enable, state_snapshot};
pub use stores::{Size, forget_id, purge, size};
pub use vivianne_facts::{defense, facts, shape, temporal};
