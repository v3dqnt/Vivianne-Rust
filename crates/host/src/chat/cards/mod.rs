//! The fenced blocks a model writes into a reply that an interface draws as cards.

pub mod chart;
pub mod parse;

/// `reply` as text and cards, with charts as the person set them.
#[must_use]
pub fn drawn(reply: &str) -> Vec<parse::Part> {
    parse::parts_for(reply, crate::saved::appearance::get().visuals)
}
