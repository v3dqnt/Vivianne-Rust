//! The Git client's engine: what a repository holds, read by running `git`. No interface.

pub mod details;
pub mod graph;
pub mod history;
pub mod log;
pub mod patch;
pub mod refs;
pub mod run;
pub mod safe;
pub mod search;

#[cfg(test)]
mod tests;

pub use details::{ChangedFile, Details};
pub use history::{Extent, History, Row};
pub use log::Scope;
pub use patch::{Patch, PatchAsk};
pub use run::GitError;
