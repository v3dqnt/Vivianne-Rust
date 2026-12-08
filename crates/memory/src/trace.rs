//! A line in the app's debug log for each thing memory does, so a person can see how well it works: what was asked,
//! how hard it looked, what it found and how long it took. The lines are written to `vivianne_core::debuglog`, which
//! is held in memory and read by the Debug pane; nothing here leaves the process. Words that look like a secret are
//! hidden before they are written. The formatting is pure.

use crate::MemoryEntry;

/// Category of every line.
const CATEGORY: &str = "memory";
/// Most hits spelled out in a line; the rest are counted.
const SHOWN: usize = 5;
const WORDS: usize = 70;

fn clip(text: &str, chars: usize) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = one_line.chars().take(chars).collect();
    let cut = crate::redact_secrets(&cut);
    if one_line.chars().count() > chars {
        format!("{cut}…")
    } else {
        cut
    }
}

/// What one recall did.
pub(crate) struct Recalled<'a> {
    /// Who asked: `tool` (the model), `context` (with a request), `topic` (a `/mem:` mention), `list` (the composer).
    pub source: &'a str,
    pub query: &'a str,
    pub depth: &'a str,
    pub took_ms: u128,
    /// Whether the query was embedded, so the search could go by meaning and not only by words.
    pub embedded: bool,
    /// Whether a model was allowed to go over the matches (it may still have skipped them on a steady topic).
    pub reranked: bool,
    pub hits: &'a [MemoryEntry],
}

/// The line for a recall: the question, the means, then each hit with its kind, its strength and its first words.
pub(crate) fn recall_line(r: &Recalled<'_>) -> String {
    let means = format!(
        "{}{}",
        if r.embedded {
            "words+meaning"
        } else {
            "words only"
        },
        if r.reranked { "+rerank" } else { "" }
    );
    let mut line = format!(
        "recall [{}] \"{}\" depth={} {means} {}ms: {} hit{}",
        r.source,
        clip(r.query, WORDS),
        r.depth,
        r.took_ms,
        r.hits.len(),
        if r.hits.len() == 1 { "" } else { "s" }
    );
    for (n, hit) in r.hits.iter().take(SHOWN).enumerate() {
        line.push_str(&format!(
            "\n  {}. [{}{}] conf {:.2}, used {}x: {}",
            n + 1,
            hit.kind,
            if hit.user_wide { ", about you" } else { "" },
            hit.confidence,
            hit.access_count,
            clip(&hit.text, WORDS)
        ));
    }
    if r.hits.len() > SHOWN {
        line.push_str(&format!("\n  … and {} more", r.hits.len() - SHOWN));
    }
    line
}

/// Writes a line to the debug log.
pub(crate) fn note(line: impl Into<String>) {
    vivianne_core::debuglog::log(CATEGORY, line);
}

/// A short event: `what` happened, with `detail` clipped and cleaned.
pub(crate) fn event(what: &str, detail: &str) {
    note(format!("{what}: {}", clip(detail, 120)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: &str, text: &str) -> MemoryEntry {
        MemoryEntry {
            id: "id".into(),
            key: "k".into(),
            text: text.into(),
            kind: kind.into(),
            session_id: None,
            created_at: 0,
            confidence: 0.9,
            access_count: 2,
            last_accessed_at: 0,
            embedding_model: None,
            user_wide: false,
        }
    }

    #[test]
    fn a_recall_line_says_what_was_asked_how_and_what_came_back() {
        let hits = [
            entry("fact", "the release branch\nis main"),
            entry("note", "x"),
        ];
        let line = recall_line(&Recalled {
            source: "tool",
            query: "which branch",
            depth: "mid",
            took_ms: 42,
            embedded: true,
            reranked: false,
            hits: &hits,
        });
        assert_eq!(
            line,
            "recall [tool] \"which branch\" depth=mid words+meaning 42ms: 2 hits\n  1. [fact] conf 0.90, used 2x: the release branch is main\n  2. [note] conf 0.90, used 2x: x"
        );
    }

    #[test]
    fn nothing_found_and_a_long_list_are_both_plain() {
        let none = recall_line(&Recalled {
            source: "topic",
            query: "q",
            depth: "low",
            took_ms: 1,
            embedded: false,
            reranked: false,
            hits: &[],
        });
        assert_eq!(
            none,
            "recall [topic] \"q\" depth=low words only 1ms: 0 hits"
        );
        let many: Vec<MemoryEntry> = (0..8).map(|n| entry("fact", &format!("f{n}"))).collect();
        let long = recall_line(&Recalled {
            source: "tool",
            query: "q",
            depth: "high",
            took_ms: 1,
            embedded: true,
            reranked: true,
            hits: &many,
        });
        assert!(
            long.contains("words+meaning+rerank") && long.ends_with("… and 3 more"),
            "{long}"
        );
    }

    #[test]
    fn a_secret_in_a_query_or_a_memory_is_hidden_and_long_words_are_cut() {
        let key = ["sk_live_", &"a".repeat(24)].concat();
        let line = recall_line(&Recalled {
            source: "tool",
            query: &format!("key {key}"),
            depth: "mid",
            took_ms: 1,
            embedded: false,
            reranked: false,
            hits: &[entry("fact", &"w ".repeat(100))],
        });
        assert!(!line.contains(&key) && line.contains("REDACTED"), "{line}");
        assert!(line.contains('…'));
    }
}
