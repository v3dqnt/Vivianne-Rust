//! The keeper: every few steps a cheap helper model compares what the agent has lately been doing with what the person
//! asked for, and says whether it has drifted. A drift becomes one short nudge that names the request again. Only the
//! helper model is asked, never the agent's own model, so watching costs little; with no helper set, it stays quiet.

use vivianne_core::{Message, Role};

/// How many steps between two looks.
pub const EVERY: usize = 8;
/// The most times one run is told it drifted.
pub const MOST: usize = 2;
/// How many of the latest messages the keeper reads.
const RECENT: usize = 14;
/// How much of each message it reads.
const PREVIEW: usize = 600;

pub const INSTRUCTION: &str = "You watch an AI coding agent for drift. You get the person's request and the agent's latest steps. \
Drift means the agent is working on something the request did not ask for, has lost a part of the request, or is polishing \
instead of finishing. Exploring, testing and fixing what its own change broke are not drift. Answer with JSON only: \
{\"drifting\": true or false, \"why\": \"one short sentence naming what was asked and what it is doing instead\"}.";

/// What the person asked for: the first message they wrote that is not something the app added.
#[must_use]
pub fn request(history: &[Message]) -> Option<&str> {
    history
        .iter()
        .find(|m| m.role == Role::User && m.context.is_none() && !m.text.trim().is_empty())
        .map(|m| m.text.as_str())
}

/// The keeper's question: the request, then the latest steps.
#[must_use]
pub fn prompt(request: &str, history: &[Message]) -> String {
    let from = history.len().saturating_sub(RECENT);
    let steps = crate::compact::render_transcript(&history[from..], PREVIEW);
    let request: String = request.chars().take(4_000).collect();
    format!("The request:\n{request}\n\nThe latest steps:\n{steps}")
}

/// The keeper's answer: drifting and why, or `None` when it did not answer in the asked shape.
#[must_use]
pub fn parse(text: &str) -> Option<(bool, String)> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    let value: serde_json::Value = serde_json::from_str(text.get(start..=end)?).ok()?;
    let drifting = value["drifting"].as_bool()?;
    let why: String = value["why"]
        .as_str()
        .unwrap_or("")
        .trim()
        .chars()
        .take(300)
        .collect();
    Some((drifting, why))
}

/// The nudge for a drift.
#[must_use]
pub fn nudge(why: &str) -> String {
    let why = if why.is_empty() {
        "your latest steps are not what the person asked for".to_owned()
    } else {
        why.to_owned()
    };
    format!("[Watch: {why}. Go back to the request, or say why this is needed for it.]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_read_even_with_words_around_it_and_a_wrong_shape_is_none() {
        assert_eq!(
            parse("Sure: {\"drifting\": true, \"why\": \"asked for a fix, restyling the page\"}"),
            Some((true, "asked for a fix, restyling the page".to_owned()))
        );
        assert_eq!(parse("{\"drifting\": false}"), Some((false, String::new())));
        assert_eq!(parse("no idea"), None);
        assert_eq!(parse("{\"drifting\": \"maybe\"}"), None);
    }

    #[test]
    fn the_request_is_the_persons_first_words_not_a_reminder() {
        let mut reminder = Message::new(Role::User, "[a reminder]");
        reminder.context = Some(vivianne_core::context::ContextSource::Reminder);
        let history = vec![reminder, Message::new(Role::User, "fix the login bug")];
        assert_eq!(request(&history), Some("fix the login bug"));
    }
}
