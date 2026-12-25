//! How a bot gets to know its person: one question at a time, each subject once, and only the owner answers.
//! Asking is speaking unasked, so it is paced like any other message.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ledger::Ledger;
use crate::pacing::Say;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Curious {
    /// The subject now waiting for an answer.
    open: Option<String>,
    /// Every subject asked about, with the answer once there is one.
    known: BTreeMap<String, Option<String>>,
}

impl Curious {
    /// Whether to put `question` about `subject` to the person now.
    pub fn ask(
        &mut self,
        subject: &str,
        question: &str,
        ledger: &mut Ledger,
        day: u64,
        minute: u32,
        per_day: u32,
    ) -> bool {
        let subject = subject.trim().to_lowercase();
        if self.open.is_some()
            || self.known.contains_key(&subject)
            || ledger.speak(day, minute, question, per_day) != Say::Now
        {
            return false;
        }
        self.known.insert(subject.clone(), None);
        self.open = Some(subject);
        true
    }

    /// Takes the answer to the open question, if `by` is the owner. `by` must come from the channel's sign-in.
    pub fn answer(&mut self, by: &str, owner: &str, text: &str) -> bool {
        if owner.is_empty() || by != owner {
            return false;
        }
        let Some(subject) = self.open.take() else {
            return false;
        };
        self.known.insert(subject, Some(text.to_owned()));
        true
    }

    /// What the person has said, by subject.
    pub fn answers(&self) -> impl Iterator<Item = (&str, &str)> {
        self.known
            .iter()
            .filter_map(|(k, v)| Some((k.as_str(), v.as_deref()?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_question_at_a_time_each_once_and_only_the_owner_answers() {
        let (mut curious, mut ledger) = (Curious::default(), Ledger::default());
        assert!(curious.ask("Priya", "Who is Priya?", &mut ledger, 1, 700, 3));
        assert!(!curious.ask("Sam", "Who is Sam?", &mut ledger, 1, 700, 3));
        assert!(!curious.answer("a stranger", "me", "my boss"));
        assert!(curious.answer("me", "me", "my sister"));
        assert!(!curious.ask("priya", "And Priya?", &mut ledger, 2, 700, 3));
        assert_eq!(curious.answers().next(), Some(("priya", "my sister")));
        assert!(!curious.ask("Sam", "Who is Sam?", &mut ledger, 2, 0, 3));
    }
}
