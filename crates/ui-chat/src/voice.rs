//! Who a message in a user's place is really from. A reviewer's findings, another thread's message and the app's own
//! notes arrive as user messages; each is drawn in its own way so they are not read as the person's words.

/// Whose words a user-role message holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Voice<'a> {
    You,
    /// A second model's review of a pull request, sent back by the developer.
    Review { by: &'a str, number: &'a str },
    /// The app itself: a bracketed note to the agent.
    App(&'a str),
}

#[must_use]
pub fn of(text: &str) -> Voice<'_> {
    if let Some(rest) = text.strip_prefix("Another model (")
        && let Some((by, rest)) = rest.split_once(") reviewed pull request #")
    {
        let number = &rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())];
        if !number.is_empty() {
            return Voice::Review { by, number };
        }
    }
    let trimmed = text.trim();
    // One bracketed sentence and nothing else is the app speaking; a person's message that merely starts with a
    // bracket has more after it.
    if let Some(inner) = trimmed.strip_prefix('[').and_then(|t| t.strip_suffix(']'))
        && !inner.contains('\n')
        && inner.split_whitespace().count() > 3
    {
        return Voice::App(inner);
    }
    Voice::You
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_review_and_an_app_note_are_told_from_the_persons_words() {
        let sent = vivianne_runtime::review::findings::to_author(12, "other-model", &[]);
        assert_eq!(of(&sent), Voice::Review { by: "other-model", number: "12" });
        assert_eq!(of("[Only 5 steps remain in this run. Finish now.]"), Voice::App("Only 5 steps remain in this run. Finish now."));
        assert_eq!(of("[x] fix this"), Voice::You);
        assert_eq!(of("[draft]"), Voice::You);
        assert_eq!(of("Another model (x) said hi"), Voice::You);
    }
}
