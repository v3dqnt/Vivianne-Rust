//! A line in the app's debug log for each thing memory does: what was asked, what it found and how long it took. The
//! lines go to `vivianne_core::debuglog`, which is held in memory and read by the Debug pane; nothing here leaves the
//! process. What looks like a secret is hidden, and what is private is only counted.

use std::fmt::Write as _;
use std::time::Duration;

use crate::defense;
use crate::facts::{Found, Hit};

const CATEGORY: &str = "memory";
/// Most hits spelled out in a line; the rest are counted.
const SHOWN: usize = 5;
const WORDS: usize = 70;

fn clip(text: &str, chars: usize) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = defense::apply_redaction(&one_line).text;
    if cut.chars().count() > chars {
        format!("{}…", cut.chars().take(chars).collect::<String>())
    } else {
        cut
    }
}

fn line(source: &str, query: &str, took: Duration, hits: &[&Hit], notes: usize) -> String {
    let mut line = format!(
        "recall [{source}] \"{}\" {}ms: {} facts, {notes} notes",
        clip(query, WORDS),
        took.as_millis(),
        hits.len()
    );
    for (n, hit) in hits.iter().take(SHOWN).enumerate() {
        let text = if hit.private {
            "(private)".to_owned()
        } else {
            clip(&hit.text, WORDS)
        };
        let _ = write!(line, "\n  {}. [{:?}] {text}", n + 1, hit.source);
    }
    line
}

/// Writes down what a recall did.
pub(crate) fn recalled(
    source: &str,
    query: &str,
    took: Duration,
    person: &Found,
    project: &Found,
    notes: usize,
) {
    let hits: Vec<&Hit> = person.hits.iter().chain(&project.hits).collect();
    vivianne_core::debuglog::log(CATEGORY, line(source, query, took, &hits, notes));
}

/// A short event: `what` happened, with `detail` clipped and cleaned.
pub(crate) fn event(what: &str, detail: &str) {
    vivianne_core::debuglog::log(CATEGORY, format!("{what}: {}", clip(detail, 120)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_in_a_query_is_hidden_and_long_words_are_cut() {
        let key = ["sk_live_", &"a".repeat(24)].concat();
        let line = line(
            "tool",
            &format!("key {key}"),
            Duration::from_millis(3),
            &[],
            0,
        );
        assert!(!line.contains(&key) && line.contains("REDACTED"), "{line}");
        assert!(clip(&"w ".repeat(100), WORDS).ends_with('…'));
    }
}
