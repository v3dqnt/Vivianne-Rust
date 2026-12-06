//! Where an open file stands in git, in words, and the size of a diff.

use serde::Serialize;
use vivianne_tools::git::diff::{self, Kind};
use vivianne_tools::git::file::{FileState, Standing};

/// How a standing is meant, so each interface gives it its own colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    Subtle,
    Warning,
    Accent,
    Success,
}

/// Lines added and removed by a unified diff.
#[must_use]
pub fn counts(patch: &str) -> (usize, usize) {
    diff::parse(patch)
        .iter()
        .fold((0, 0), |(added, removed), line| match line.kind {
            Kind::Add => (added + 1, removed),
            Kind::Del => (added, removed + 1),
            Kind::Ctx | Kind::Hunk => (added, removed),
        })
}

/// What is said of the file.
#[must_use]
pub fn standing(state: &FileState) -> (String, Tone) {
    let main = state
        .main
        .as_deref()
        .map_or("main", |m| m.trim_start_matches("origin/"));
    let main = if main == "HEAD" { "main" } else { main };
    match state.standing {
        Standing::Untracked => ("Not in git".to_owned(), Tone::Subtle),
        Standing::New => ("New, not committed".to_owned(), Tone::Warning),
        Standing::Uncommitted => ("Not committed".to_owned(), Tone::Warning),
        Standing::Unmerged => (format!("Not merged into {main}"), Tone::Accent),
        Standing::Merged if state.main.is_some() => (format!("Merged into {main}"), Tone::Success),
        Standing::Merged => ("Committed".to_owned(), Tone::Success),
    }
}

/// The branch's diff is worth showing only when it says more than the uncommitted one: with nothing committed on the
/// branch they are the same.
#[must_use]
pub fn branch_adds(state: &FileState) -> bool {
    !state.branch.is_empty() && state.branch != state.uncommitted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diffs_added_and_removed_lines_are_counted_without_its_headers() {
        let patch =
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n+three\n";
        assert_eq!(counts(patch), (2, 1));
        assert_eq!(counts(""), (0, 0));
    }

    #[test]
    fn a_standing_names_the_main_branch_without_its_remote() {
        let state = FileState {
            standing: Standing::Unmerged,
            main: Some("origin/trunk".to_owned()),
            uncommitted: String::new(),
            branch: "x".to_owned(),
        };
        assert_eq!(
            standing(&state),
            ("Not merged into trunk".to_owned(), Tone::Accent)
        );
        assert!(branch_adds(&state));
    }
}
