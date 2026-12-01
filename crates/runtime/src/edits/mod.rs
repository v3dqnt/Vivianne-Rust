//! The edit history: every change to a project's files, with what caused it. Design: `docs/plans/change-history.md`.

mod attribution;
mod guard;
mod project;
mod record;
mod runs;
mod store;
mod timeline;
mod watch;

pub use project::{Project, key_of};
pub use record::{Recording, Turn, attach, current};
pub use store::{Content, Entry, Error, Limits, Origin, Source, Store};
pub use timeline::{Changed, Moment, moments, patch};
pub use watch::Watching;
