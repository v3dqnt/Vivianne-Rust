//! The edit history: every change to a project's files, with what caused it. Design: `docs/plans/change-history.md`.

mod store;

pub use store::{Content, Entry, Error, Limits, Origin, Source, Store};
