//! The edit history: every change to a project's files, with what caused it. Design: `docs/plans/change-history.md`.

mod attribution;
mod git;
mod guard;
mod project;
mod read;
mod record;
mod runs;
mod store;
mod timeline;
mod watch;

pub use read::{NoDiff, Timeline};
pub use record::{Recording, attach};
pub(crate) use record::{Turn, current};
pub use store::{Origin, Source};
pub use timeline::{Changed, Kind, Moment};
pub use watch::Watching;

// How the history is kept, which only this module and tests need to know.
#[cfg(test)]
pub(crate) use project::Project;
#[cfg(test)]
pub(crate) use store::{Content, Entry, Limits};
