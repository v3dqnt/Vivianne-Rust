//! A second model reviews a pull request (`docs/plans/pr-review.md`): which thread opened it, that the reviewer is
//! another model than that thread's, what it is asked, what it found, and what is sent back to the author.

pub mod author;
pub mod findings;
pub mod guide;
pub mod local;
pub mod prompt;
mod run;
pub mod scan;
pub mod store;

pub use author::{PullRef, same_model};
pub use findings::{Finding, Place, Severity, locate};
pub use run::{Request, creator, opened_by_tool, running, start, stop};
pub use store::{Outcome, Review, Reviewer, Settings};
