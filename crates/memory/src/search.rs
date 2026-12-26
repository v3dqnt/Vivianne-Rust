//! Looking through a memory by hand, for the Memory page: everything in it can be found, read and forgotten.

use crate::facts::{Ask, Source};
use crate::state::USER_ROOT;
use crate::stores;
use crate::sync::Part;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub id: String,
    /// Whom a fact is about; empty for a note.
    pub about: String,
    pub text: String,
    /// Milliseconds since 1970.
    pub at: i64,
    /// How it is known: `said`, `read`, `guessed`, or `conversation` for a note.
    pub from: &'static str,
}

const MOST: usize = 30;

/// What the person's memory and this project's hold on `query`, best first, or the newest when it is empty.
pub async fn search(root: &str, query: &str) -> Vec<Line> {
    among(&[USER_ROOT, root], query).await
}

/// The newest of one memory the account shares: the person's, or all their projects'.
pub async fn of_part(part: Part) -> Vec<Line> {
    among(&[part.root()], "").await
}

async fn among(places: &[&str], query: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for &place in places {
        let query = query.trim().to_owned();
        lines.extend(
            stores::look(place, move |m| {
                let (hits, notes) = if query.is_empty() {
                    (m.latest(MOST)?, m.latest_notes(MOST)?)
                } else {
                    let ask = Ask {
                        request: &query,
                        limit: MOST,
                        as_of: None,
                    };
                    (m.recall(&ask)?.hits, m.notes_on(&query, None, MOST)?)
                };
                let facts = hits.into_iter().map(|h| Line {
                    id: h.id,
                    about: h.about,
                    text: h.text,
                    at: h.began,
                    from: match h.source {
                        Source::Said => "said",
                        Source::Seen => "read",
                        Source::Inferred => "guessed",
                    },
                });
                let notes = notes.into_iter().map(|n| Line {
                    id: n.id,
                    about: String::new(),
                    text: n.text,
                    at: n.at,
                    from: "conversation",
                });
                Ok(facts.chain(notes).collect::<Vec<_>>())
            })
            .await,
        );
    }
    // Facts first: a conversation says less.
    lines.sort_by_key(|l| l.from == "conversation");
    lines
}
