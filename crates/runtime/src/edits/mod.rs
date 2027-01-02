//! The edit history: every change to a project's files, with what caused it. Design: `docs/plans/change-history.md`.

mod after;
mod attribution;
mod git;
mod guard;
mod plan;
mod project;
mod read;
mod record;
mod runs;
mod store;
mod timeline;
mod uncommitted;
mod undo;
mod watch;

pub use after::{AfterEdits, RanAfter, after_edits_in, after_edits_of, after_last_edit};
pub(crate) use guard::secret_name;
pub use plan::{Planned, Step, of_turn_on};
pub use read::{NoDiff, Timeline};
pub use record::{Recording, attach};
pub(crate) use record::{Turn, current};
pub use store::{Origin, Source};
pub use timeline::{Changed, Kind, Moment};
pub use uncommitted::uncommitted;
pub use undo::{Did, UndoRefused, Undone};
pub use watch::{NOISY, Watching};

// How the history is kept, which only this module and tests need to know.
#[cfg(test)]
pub(crate) use project::Project;
#[cfg(test)]
pub(crate) use store::{Content, Entry, Limits};

/// git in `dir` with a committer of its own, for this module's tests.
#[cfg(test)]
fn test_git(dir: &std::path::Path, args: &[&str]) {
    let done = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.test",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(done.status.success(), "{args:?}");
}
