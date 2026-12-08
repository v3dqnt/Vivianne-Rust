//! When main moves: what an agent is told before its next turn. It is told; nothing is rebased or merged for it.

use std::fmt::Write;

use crate::claims::{Claim, Scope, overlap};
use crate::text::clean;

/// Whether the tip seen now is news. The first sight of a tip is not.
#[must_use]
pub fn is_news(known: Option<&str>, tip: &str) -> bool {
    let tip: String = tip.chars().filter(char::is_ascii_hexdigit).collect();
    !tip.is_empty() && known.is_some_and(|k| k != tip)
}

/// The note for the next turn: one or two short lines. `changed` are the paths that changed on main; `mine` are the
/// paths this worktree changed; `claims` what this agent holds.
#[must_use]
#[allow(clippy::too_many_arguments)] // Every argument is a different fact about one move; a struct would only rename them.
pub fn note(
    commit: &str,
    pr: Option<u64>,
    title: &str,
    behind: u32,
    changed: &[String],
    mine: &[String],
    claims: &[Claim],
    now: u64,
) -> String {
    let short: String = commit.chars().take(7).collect();
    let what = match pr {
        Some(n) => format!(
            "{short} (PR {n}, \"{}\")",
            clean(title, 80).replace('"', "'")
        ),
        None => short,
    };
    let mut text = format!("Main moved to {what}; this branch is {behind} behind.");
    let mut clash: Vec<&str> = changed
        .iter()
        .filter(|path| {
            let one = Scope {
                areas: Vec::new(),
                paths: vec![(*path).clone()],
            };
            mine.contains(path)
                || claims
                    .iter()
                    .any(|c| c.live(now) && overlap(&c.scope, &one))
        })
        .map(String::as_str)
        .collect();
    clash.truncate(3);
    if !clash.is_empty() {
        let _ = write!(
            text,
            " It changed {}, which you are working on.",
            clash.join(", ")
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_changed_tip_is_news_and_the_first_one_is_not() {
        assert!(!is_news(None, "abc1234"));
        assert!(!is_news(Some("abc1234"), "abc1234"));
        assert!(is_news(Some("abc1234"), "def5678"));
        assert!(!is_news(Some("abc1234"), ""));
    }

    #[test]
    fn the_note_says_what_moved_how_far_behind_and_what_overlaps() {
        let changed = vec!["src/auth.rs".to_owned(), "README.md".to_owned()];
        let mine = vec!["src/auth.rs".to_owned()];
        let text = note(
            "abcdef0123",
            Some(41),
            "Add \"retries\"",
            3,
            &changed,
            &mine,
            &[],
            0,
        );
        assert_eq!(
            text,
            "Main moved to abcdef0 (PR 41, \"Add 'retries'\"); this branch is 3 behind. It changed src/auth.rs, which you are working on."
        );
        let calm = note("abcdef0123", None, "", 1, &changed, &[], &[], 0);
        assert_eq!(calm, "Main moved to abcdef0; this branch is 1 behind.");
    }
}
