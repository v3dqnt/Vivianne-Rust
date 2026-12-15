//! The LLM council (docs/plans/council.md): three or more different reviewers — API models, ACP coding agents, or a
//! mix — that are shown the same finished work and each judge it on their own, merged into one verdict.
//!
//! This is not the advisor (`crate::advisor`): the advisor is a single bigger model a smaller one consults while it
//! works; a council is a panel shown work once it is done. They share two pure primitives (the reply shape in
//! `advisor::reply` and the round limits in `advisor::rounds`) because both need the same answer shape and the same
//! "stop asking" rule, not because one is built from the other.

pub mod acp_counsel;
pub mod merge;
mod tool;

use std::sync::{Arc, Mutex, PoisonError};

use vivianne_core::Message;

use crate::advisor::{Breaker, Counsel, GIVEN_UP, Outcome, Sight, Step, consult, rounds};

pub use acp_counsel::AcpCounsel;
pub use tool::CouncilReview;

/// What one member said, or why it did not answer.
type Voice = (String, Result<crate::advisor::Verdict, String>);

/// A council in a thread: its members, what the agent last sent, and the rounds of the question in hand.
pub struct Council {
    members: Vec<(String, Arc<dyn Counsel>)>,
    sight: Mutex<Sight>,
    earlier: Mutex<Vec<Vec<String>>>,
    breaker: Breaker,
}

#[allow(clippy::missing_fields_in_debug)]
impl std::fmt::Debug for Council {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Council")
            .field(
                "members",
                &self.members.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl Council {
    /// `members` is each seat with the name shown beside its points; `vivianne_core::council::parse` and the
    /// caller's own lookup say which seats are built, so this takes whatever list results, already named.
    #[must_use]
    pub fn new(members: Vec<(String, Arc<dyn Counsel>)>) -> Arc<Self> {
        Arc::new(Self {
            members,
            sight: Mutex::new(Sight::default()),
            earlier: Mutex::new(Vec::new()),
            breaker: Breaker::default(),
        })
    }

    /// Called by the loop before each model call, with exactly what that call sends.
    pub fn see(&self, system: Option<String>, messages: &[Message]) {
        *self.sight.lock().unwrap_or_else(PoisonError::into_inner) = Sight {
            system,
            messages: messages.to_vec(),
        };
    }

    /// Asks every member at once, merges what answered, then lets `rounds` say what follows. A council where fewer
    /// than [`merge::MIN_ANSWERING`] members answer counts as down for this round.
    pub async fn review(&self, question: &str, facts: &[String], draft: Option<&str>) -> Outcome {
        let sight = self
            .sight
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if self.breaker.open() {
            return Outcome::Unavailable(GIVEN_UP.to_owned());
        }
        let asked = self.members.iter().map(|(name, counsel)| {
            let sight = &sight;
            async move {
                (
                    name.clone(),
                    consult(counsel.as_ref(), sight, question, facts, draft).await,
                )
            }
        });
        let voices: Vec<Voice> = futures::future::join_all(asked).await;
        let (mut answered, mut failed) = (Vec::new(), Vec::new());
        for (name, result) in voices {
            match result {
                Ok(verdict) => answered.push((name, verdict)),
                Err(why) => failed.push(format!("{name}: {why}")),
            }
        }
        if answered.len() < merge::MIN_ANSWERING {
            self.breaker.failed();
            self.earlier
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clear();
            let why = failed.join("; ");
            return Outcome::Unavailable(if why.is_empty() {
                "not enough members answered".to_owned()
            } else {
                why
            });
        }
        self.breaker.worked();
        let verdict = merge::merge(&answered);
        let mut earlier = self.earlier.lock().unwrap_or_else(PoisonError::into_inner);
        let step = rounds::next(&earlier, verdict);
        match &step {
            Step::Ask(needs) => earlier.push(needs.clone()),
            Step::Done(_) | Step::GiveUp(_) => earlier.clear(),
        }
        Outcome::Heard(step)
    }
}

#[cfg(test)]
mod tests;
