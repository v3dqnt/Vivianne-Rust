//! A message as it is to be drawn: credentials masked until asked for, the passages it replies to set apart, and
//! whose voice it is (the person's, another model's review, or a note the app put in).

use serde::Serialize;
use vivianne_runtime::{quotes, secrets};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Voice {
    You,
    Review,
    App,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub voice: Voice,
    /// What a framed voice is headed with.
    pub heading: Option<String>,
    pub quotes: Vec<String>,
    pub body: String,
    /// It holds something that is masked until asked for.
    pub secret: bool,
    /// What a copy of it, or a quote of it, holds: always masked.
    pub copy: String,
}

/// `revealed` draws a credential as written.
#[must_use]
pub fn shown(text: &str, revealed: bool) -> Shown {
    let masked = secrets::mask(text);
    let secret = masked != text;
    let drawn = if revealed { text } else { &masked };
    let (voice, heading, said) = voice(drawn);
    let split = quotes::split(said);
    // Only the person quotes; with nothing quoted the words stay exactly as they are.
    let (quotes, body) = if voice == Voice::You && !split.quotes.is_empty() {
        (split.quotes, split.body)
    } else {
        (Vec::new(), said.to_owned())
    };
    Shown {
        voice,
        heading,
        quotes,
        body,
        secret,
        copy: masked,
    }
}

/// Whose words these are, what they are headed with, and what is under the heading.
fn voice(text: &str) -> (Voice, Option<String>, &str) {
    if let Some(rest) = text.strip_prefix("Another model (")
        && let Some((by, rest)) = rest.split_once(") reviewed pull request #")
    {
        let number = &rest[..rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len())];
        if !number.is_empty() {
            let under = text.split_once('\n').map_or("", |(_, rest)| rest);
            return (
                Voice::Review,
                Some(format!("Review of pull request #{number} by {by}")),
                under,
            );
        }
    }
    // One bracketed sentence and nothing else is the app speaking.
    if let Some(inner) = text
        .trim()
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix(']'))
        && !inner.contains('\n')
        && inner.split_whitespace().count() > 3
    {
        return (Voice::App, Some("Note to the agent".to_owned()), inner);
    }
    (Voice::You, None, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "sk-abcdefghij1234567890abcd";

    #[test]
    fn a_credential_is_masked_until_asked_for_and_never_copied() {
        let said = format!("why does {KEY} fail");
        let hidden = shown(&said, false);
        assert!(hidden.secret);
        assert!(
            !hidden.body.contains(KEY) && !hidden.copy.contains(KEY),
            "{hidden:?}"
        );
        let open = shown(&said, true);
        assert_eq!(open.body, said);
        assert!(!open.copy.contains(KEY));
        assert!(!shown("plain words", false).secret);
    }

    #[test]
    fn quoted_passages_are_set_apart_from_what_was_said_under_them() {
        let said = shown("> the first\n> passage\n\nwhy?", false);
        assert_eq!(
            (said.voice, said.quotes, said.body.as_str()),
            (Voice::You, vec!["the first\npassage".to_owned()], "why?")
        );
    }

    #[test]
    fn a_review_and_a_bracketed_note_are_not_the_persons_voice() {
        let review = shown(
            "Another model (opus) reviewed pull request #12:\nIt leaks.",
            false,
        );
        assert_eq!(review.voice, Voice::Review);
        assert_eq!(
            review.heading.as_deref(),
            Some("Review of pull request #12 by opus")
        );
        assert_eq!(review.body, "It leaks.");
        let note = shown("[The files were changed outside the app]", false);
        assert_eq!(
            (note.voice, note.heading.as_deref(), note.body.as_str()),
            (
                Voice::App,
                Some("Note to the agent"),
                "The files were changed outside the app"
            )
        );
        // A person's message that merely starts with a bracket has more after it.
        assert_eq!(
            shown("[a link] and more words after it]\nsecond", false).voice,
            Voice::You
        );
        assert_eq!(shown("[one two three]", false).voice, Voice::You);
    }
}
