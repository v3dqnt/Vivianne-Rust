//! Cards a model writes into a reply as fenced blocks: ```` ```context ```` for the passages it drew on and
//! ```` ```recommendation ```` for a choice it puts to the person. Any model can write them; one that gets the JSON
//! wrong has its block shown as the code it is.

use crate::saved::appearance::Visuals;
use serde::{Deserialize, Serialize};

use super::chart::{self, Chart};

/// What the model is told about the cards. It is on every request, so it is kept short.
pub const GUIDE: &str = "

The chat draws fenced blocks as cards; valid JSON only. ```recommendation {\"question\",\"options\":[{\"short\",\"body\",\"confidence\":0-3}]}: put a choice only the user can make here, best option first, instead of asking in prose. ```context {\"chunks\":[{\"title\",\"body\",\"source\"}]}: the passages you relied on, when you answer from files or memory.";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Chunk {
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Context {
    #[serde(default)]
    pub title: String,
    pub chunks: Vec<Chunk>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Choice {
    /// One line naming it.
    pub short: String,
    /// The sentence shown when it is the recommended one.
    #[serde(default)]
    pub body: String,
    /// 0 (no signal) to 3 (high confidence).
    #[serde(default)]
    pub confidence: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Recommendation {
    pub question: String,
    /// The first is the recommended one.
    pub options: Vec<Choice>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Part {
    Text(String),
    Context(Context),
    Recommendation(Recommendation),
    Chart(Chart),
}

/// The words for how sure a choice is.
#[must_use]
pub fn confidence(level: u8) -> &'static str {
    match level {
        0 => "No signal",
        1 => "Low confidence",
        2 => "Needs review",
        _ => "High confidence",
    }
}

fn card(kind: &str, json: &str) -> Option<Part> {
    match kind {
        "context" => serde_json::from_str::<Context>(json)
            .ok()
            .filter(|c| !c.chunks.is_empty())
            .map(Part::Context),
        "recommendation" => serde_json::from_str::<Recommendation>(json)
            .ok()
            .filter(|r| !r.options.is_empty())
            .map(Part::Recommendation),
        "chart" => chart::parse(json).map(Part::Chart),
        _ => None,
    }
}

/// `reply` as text and cards, in order, with charts drawn as the default setting says. A block still being written, or
/// that does not parse, stays text.
#[must_use]
pub fn parts(reply: &str) -> Vec<Part> {
    parts_for(reply, Visuals::default())
}

/// `reply` as text and cards for the chosen visual setting. Under `Never` a chart block stays shown as the code it is.
#[must_use]
pub fn parts_for(reply: &str, visuals: Visuals) -> Vec<Part> {
    let mut found = Vec::new();
    let mut text = String::new();
    let mut lines = reply.split_inclusive('\n');
    while let Some(line) = lines.next() {
        let Some(kind) = line.trim().strip_prefix("```").map(str::trim).filter(|k| {
            matches!(*k, "context" | "recommendation" | "chart")
                && (visuals != Visuals::Never || *k != "chart")
        }) else {
            text.push_str(line);
            continue;
        };
        let mut block = String::new();
        let mut closed = None;
        for inner in lines.by_ref() {
            if inner.trim() == "```" {
                closed = Some(inner);
                break;
            }
            block.push_str(inner);
        }
        match closed.and_then(|end| card(kind, &block).map(|made| (made, end))) {
            Some((made, _)) => {
                if !text.trim().is_empty() {
                    found.push(Part::Text(std::mem::take(&mut text)));
                }
                text.clear();
                found.push(made);
            }
            None => {
                text.push_str(line);
                text.push_str(&block);
                text.push_str(closed.unwrap_or_default());
            }
        }
    }
    if !text.trim().is_empty() {
        found.push(Part::Text(text));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_is_short_and_names_both_blocks() {
        assert!(GUIDE.len() / 4 <= 130, "about {} tokens", GUIDE.len() / 4);
        assert!(GUIDE.contains("```context") && GUIDE.contains("```recommendation"));
    }

    #[test]
    fn cards_are_found_between_text_and_a_bad_or_open_block_stays_as_it_was() {
        let reply = "Before.\n```context\n{\"chunks\":[{\"title\":\"a\",\"body\":\"b\",\"source\":\"f.rs\"}]}\n```\nAfter.\n```recommendation\n{\"question\":\"Q?\",\"options\":[{\"short\":\"x\",\"confidence\":3}]}\n```\n";
        let parts = parts(reply);
        assert_eq!(parts.len(), 4);
        assert!(matches!(&parts[1], Part::Context(c) if c.chunks[0].source == "f.rs"));
        assert!(matches!(&parts[3], Part::Recommendation(r) if r.options[0].confidence == 3));
        for broken in [
            "```context\n{oops}\n```",
            "```recommendation\n{\"question\":\"Q\",\"options\":[]}\n```",
            "```context\n{\"chunks\":[",
        ] {
            assert_eq!(super::parts(broken), [Part::Text(broken.to_owned())]);
        }
        assert_eq!(confidence(9), "High confidence");
    }

    #[test]
    fn a_chart_is_a_card_unless_the_setting_says_never() {
        let reply = "Sales:\n```chart\n{\"kind\":\"bar\",\"title\":\"Sales\",\"labels\":[\"Jan\"],\"values\":[3]}\n```\n";
        let drawn = parts_for(reply, Visuals::Helps);
        assert_eq!(drawn.len(), 2);
        assert!(matches!(&drawn[1], Part::Chart(c) if c.values == [3.0] && c.title == "Sales"));
        assert_eq!(parts_for(reply, Visuals::Always), drawn);
        assert_eq!(
            parts_for(reply, Visuals::Never),
            [Part::Text(reply.to_owned())]
        );
    }

    #[test]
    fn a_chart_still_being_written_or_not_drawable_stays_text() {
        let open = "Partly:\n```chart\n{\"kind\":\"bar\",";
        assert_eq!(
            parts_for(open, Visuals::Always),
            [Part::Text(open.to_owned())]
        );
        let bad = "```chart\n{\"kind\":\"bar\",\"title\":\"t\",\"labels\":[\"a\"],\"values\":[1,2]}\n```\n";
        assert_eq!(
            parts_for(bad, Visuals::Always),
            [Part::Text(bad.to_owned())]
        );
    }
}
