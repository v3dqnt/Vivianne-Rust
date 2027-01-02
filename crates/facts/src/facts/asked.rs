//! A request as it was understood, and which facts may answer it.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use super::links::Proof;
use super::slots::Slot;
use super::store::ME;
use super::{Fact, people, ties};

/// Words that make what follows their "to" or "from" a place.
pub(super) const GOING: &[&str] = &[
    "go",
    "goes",
    "going",
    "went",
    "gone",
    "been",
    "travel",
    "travelled",
    "traveled",
    "traveling",
    "travelling",
    "trip",
    "trips",
    "fly",
    "flying",
    "flew",
    "flight",
    "flights",
    "drive",
    "drove",
    "moved",
    "train",
];

/// A step the request needs and memory does not have.
#[derive(Debug)]
pub(super) enum Lost {
    /// Who the `label` of someone is.
    Tie(i64, String),
    Slot(i64, &'static Slot),
}

#[allow(clippy::struct_excessive_bools)] // each is its own yes or no about the request
pub(super) struct Reading {
    pub(super) words: Vec<String>,
    /// Words already understood: a name, a relation, a step.
    pub(super) used: Vec<bool>,
    pub(super) subjects: Vec<i64>,
    /// Places and companies named beside someone, or to find someone by.
    pub(super) topics: Vec<i64>,
    /// How those reached by steps were reached.
    pub(super) by: HashMap<i64, Proof>,
    /// People who share a name in the request and are not the one meant.
    pub(super) not: HashSet<i64>,
    /// Groups of the person's people that are asked among: "which of my friends".
    pub(super) among: Vec<Vec<(i64, Proof)>>,
    pub(super) slots: Vec<&'static Slot>,
    pub(super) unclear: Option<String>,
    pub(super) lost: Option<Lost>,
    pub(super) past: bool,
    /// It asks one person's slots and nothing more: "when is my sister's birthday".
    pub(super) plain: bool,
    pub(super) seeks: bool,
    /// The two whose connection is asked for.
    pub(super) joins: Option<(i64, i64)>,
    /// Only for what both have.
    pub(super) common: bool,
}

impl Reading {
    /// Whether a fact may answer when a step is not known. One that speaks of whom was asked for, unnamed ("My wife's
    /// birthday is August 9"), does. What was asked, told of someone else, never does; the rest of a longer request
    /// ("write to my manager in metric units") still finds its own.
    pub(super) fn may(&self, conn: &Connection, fact: &Fact) -> bool {
        let (anchor, label) = match &self.lost {
            None => return true,
            Some(Lost::Tie(anchor, label)) => (*anchor, Some(label)),
            Some(Lost::Slot(anchor, _)) => (*anchor, None),
        };
        if let Some(label) = label {
            let said = people::telling(&fact.text);
            let of = fact.subject == anchor
                || people::is_person(conn, fact.subject).is_ok_and(|person| !person);
            // "Arjun is Meera's brother" speaks of a brother, and not of his.
            let tie = fact.slot.as_deref() == Some("relationship");
            if of && !tie && people::telling(label).iter().all(|w| said.contains(w)) {
                return true;
            }
        }
        !self.plain
            && (self.subjects.contains(&fact.subject)
                || (fact.subject == ME || fact.subject != anchor)
                    && !self
                        .slots
                        .iter()
                        .any(|s| Some(s.name) == fact.slot.as_deref()))
    }

    /// Whether a fact says of someone else what was asked of one: Amaan's phone number is not Aman's, however alike the
    /// words. What the person said of themselves with the one asked about ("Priya and I love sushi") is not another's.
    pub(super) fn of_another(&self, conn: &Connection, fact: &Fact) -> bool {
        let slot = self
            .slots
            .iter()
            .any(|s| Some(s.name) == fact.slot.as_deref());
        let theirs = |id: &i64| self.subjects.contains(id) || self.topics.contains(id);
        slot && !self.seeks
            && self.among.is_empty()
            && !self.subjects.is_empty()
            && !theirs(&fact.subject)
            && !fact.object.as_ref().is_some_and(theirs)
            && fact.subject != ME
            && people::is_person(conn, fact.subject).unwrap_or(true)
    }

    /// Whether the step that is not known is worth asking about.
    pub(super) fn asks(&self) -> bool {
        self.plain
            && !matches!(&self.lost, Some(Lost::Tie(ME, label)) if ties::thing(&people::relation(label)))
    }
}
