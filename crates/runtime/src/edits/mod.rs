//! The edit history: every change to a project's files, with what caused it. Design: `docs/plans/change-history.md`.

mod project;
mod record;
mod store;
mod timeline;
mod watch;

pub use project::{Project, key_of};
pub use record::{Recording, Running, attach, current, origin_of, scope};
pub use store::{Content, Entry, Error, Limits, Origin, Source, Store};
pub use timeline::{Changed, Moment, moments, patch};
pub use watch::Watching;
