//! The project's shared memory: notes any member's agent adds after a compaction, kept apart from this person's own
//! (local) memory and always labelled. Append-only: an entry is added, superseded or retracted, never edited.
//!
//! The secret and personal-data scrub (`memory::defense`) runs in the host before a note gets here; this module checks
//! the shape, the size, repeats and the daily cap, and holds the rule for who may retract.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use vivianne_projects::model::Policy;
use vivianne_projects::permission::{Permission, Role, grants};

use crate::text::clean;

pub const MAX_NOTE_CHARS: usize = 600;
pub const MIN_NOTE_CHARS: usize = 12;
/// Notes one agent may add in a day.
pub const DAILY_PER_AGENT: usize = 20;
/// Entries a project keeps live (R3.7); older ones are folded into a page by the consolidation job.
pub const MAX_LIVE_PER_PROJECT: usize = 5_000;
const DAY_MS: u64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Rule,
    Standard,
    Goal,
    Decision,
    Gotcha,
    Learned,
}

impl Kind {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Rule => "rule",
            Self::Standard => "standard",
            Self::Goal => "goal",
            Self::Decision => "decision",
            Self::Gotcha => "gotcha",
            Self::Learned => "learned",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Live,
    Retracted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub project: String,
    pub kind: Kind,
    pub text: String,
    pub member: String,
    pub agent: String,
    /// A hash of the thread it came from, never the thread.
    pub source: String,
    pub created_at: u64,
    pub supersedes: Option<String>,
    pub status: Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refuse {
    Empty,
    TooShort,
    Duplicate,
    DailyCap,
}

/// A fingerprint that ignores case, punctuation and spacing, so a repeated note is found.
#[must_use]
pub fn fingerprint(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        for byte in word.to_lowercase().bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        hash ^= 0x20;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Remembers what an agent has added lately, to refuse repeats and keep to the daily cap.
#[derive(Debug, Default)]
pub struct Admission {
    seen: BTreeSet<u64>,
    per_day: BTreeMap<(String, u64), usize>,
}

impl Admission {
    /// Seeds the repeat check with entries already in the project.
    pub fn know(&mut self, entries: &[Entry]) {
        self.seen.extend(
            entries
                .iter()
                .filter(|e| e.status == Status::Live)
                .map(|e| fingerprint(&e.text)),
        );
    }

    /// Cleans `text` and decides whether it may be added. The cleaned text to store, or why not.
    ///
    /// # Errors
    /// Empty, too short to say anything, a repeat, or over the agent's daily cap.
    pub fn admit(&mut self, agent: &str, text: &str, now: u64) -> Result<String, Refuse> {
        let text = clean(text, MAX_NOTE_CHARS);
        if text.is_empty() {
            return Err(Refuse::Empty);
        }
        if text.chars().count() < MIN_NOTE_CHARS {
            return Err(Refuse::TooShort);
        }
        let print = fingerprint(&text);
        if self.seen.contains(&print) {
            return Err(Refuse::Duplicate);
        }
        let today = self
            .per_day
            .entry((agent.to_owned(), now / DAY_MS))
            .or_insert(0);
        if *today >= DAILY_PER_AGENT {
            return Err(Refuse::DailyCap);
        }
        *today += 1;
        self.seen.insert(print);
        Ok(text)
    }
}

/// Retracting writes a new row; the entry stays in the history. Maintainers and above, by the role table.
#[must_use]
pub fn may_retract(role: Role) -> bool {
    grants(role, Permission::RetractMemory, &Policy::default())
}

/// The retraction of `entry`, as the row to append.
///
/// # Errors
/// `role` may not retract.
pub fn retract(
    entry: &Entry,
    role: Role,
    by_member: &str,
    now: u64,
    id: &str,
) -> Result<Entry, &'static str> {
    if !may_retract(role) {
        return Err("only a maintainer can retract a shared note");
    }
    Ok(Entry {
        id: id.into(),
        member: by_member.into(),
        created_at: now,
        supersedes: Some(entry.id.clone()),
        status: Status::Retracted,
        ..entry.clone()
    })
}

/// The entries that count: not retracted, and not replaced by a later one.
#[must_use]
pub fn live(entries: &[Entry]) -> Vec<&Entry> {
    let gone: BTreeSet<&str> = entries
        .iter()
        .filter_map(|e| e.supersedes.as_deref())
        .collect();
    let mut out: Vec<&Entry> = entries
        .iter()
        .filter(|e| e.status == Status::Live && !gone.contains(e.id.as_str()))
        .collect();
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then(b.created_at.cmp(&a.created_at)));
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Local,
    Shared,
}

/// One recalled note with where it came from, so the model and the Memory page can tell the two apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recalled {
    pub origin: Origin,
    pub text: String,
}

impl Recalled {
    /// How the model sees it: the origin first.
    #[must_use]
    pub fn line(&self) -> String {
        let tag = match self.origin {
            Origin::Local => "local",
            Origin::Shared => "shared",
        };
        format!("[{tag}] {}", self.text)
    }
}

/// Local recall first (it ranked itself), then the project's live rules, standards and decisions, `max` in all.
#[must_use]
pub fn merge_recall(local: &[String], shared: &[Entry], max: usize) -> Vec<Recalled> {
    let mut out: Vec<Recalled> = local
        .iter()
        .map(|t| Recalled {
            origin: Origin::Local,
            text: t.clone(),
        })
        .collect();
    out.extend(live(shared).into_iter().map(|e| Recalled {
        origin: Origin::Shared,
        text: e.text.clone(),
    }));
    out.truncate(max);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, kind: Kind, text: &str, at: u64) -> Entry {
        Entry {
            id: id.into(),
            project: "p".into(),
            kind,
            text: text.into(),
            member: "ann".into(),
            agent: "a1".into(),
            source: "h".into(),
            created_at: at,
            supersedes: None,
            status: Status::Live,
        }
    }

    #[test]
    fn a_note_is_cleaned_sized_and_not_repeated() {
        let mut gate = Admission::default();
        assert_eq!(gate.admit("a1", "   ", 0), Err(Refuse::Empty));
        assert_eq!(gate.admit("a1", "too short", 0), Err(Refuse::TooShort));
        let first = gate.admit("a1", "Use the Store trait for every database access.", 0);
        assert_eq!(
            first.as_deref(),
            Ok("Use the Store trait for every database access.")
        );
        assert_eq!(
            gate.admit("a2", "use the STORE trait,  for every database access", 0),
            Err(Refuse::Duplicate)
        );
        assert_eq!(
            gate.admit("a1", &"x".repeat(2_000), 0)
                .map(|t| t.chars().count()),
            Ok(MAX_NOTE_CHARS)
        );
    }

    #[test]
    fn one_agent_has_a_daily_cap_and_a_new_day_a_fresh_one() {
        let mut gate = Admission::default();
        for n in 0..DAILY_PER_AGENT {
            assert!(
                gate.admit(
                    "a1",
                    &format!("a distinct project fact number {n} here"),
                    1_000
                )
                .is_ok()
            );
        }
        assert_eq!(
            gate.admit("a1", "one more distinct project fact too many", 2_000),
            Err(Refuse::DailyCap)
        );
        assert!(
            gate.admit("a2", "another agent may still add a note today", 2_000)
                .is_ok()
        );
        assert!(
            gate.admit("a1", "the next day the same agent adds again", DAY_MS + 1)
                .is_ok()
        );
    }

    #[test]
    fn known_entries_count_as_repeats() {
        let mut gate = Admission::default();
        gate.know(&[entry("e1", Kind::Rule, "Never push to main directly.", 1)]);
        assert_eq!(
            gate.admit("a1", "never push to main directly", 0),
            Err(Refuse::Duplicate)
        );
    }

    #[test]
    fn only_a_maintainer_retracts_and_the_old_row_stays() {
        let note = entry("e1", Kind::Rule, "Never push to main directly.", 1);
        assert!(retract(&note, Role::Contributor, "bob", 5, "e2").is_err());
        let Ok(row) = retract(&note, Role::Maintainer, "bob", 5, "e2") else {
            unreachable!("allowed")
        };
        assert_eq!(
            (row.status, row.supersedes.as_deref(), row.member.as_str()),
            (Status::Retracted, Some("e1"), "bob")
        );
        let all = [note, row];
        assert!(live(&all).is_empty());
    }

    #[test]
    fn what_replaces_an_entry_hides_it_and_rules_come_first() {
        let old = entry("e1", Kind::Decision, "We use SQLite for the hub.", 1);
        let mut newer = entry("e2", Kind::Decision, "We use Postgres for the hub.", 2);
        newer.supersedes = Some("e1".into());
        let rule = entry("e3", Kind::Rule, "Run clippy before every push.", 0);
        let all = [old, newer, rule];
        let kept = live(&all);
        assert_eq!(
            kept.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["e3", "e2"]
        );
    }

    #[test]
    fn recall_labels_each_note_with_where_it_lives() {
        let shared = [entry("e1", Kind::Rule, "Run clippy before every push.", 1)];
        let got = merge_recall(&["I prefer tabs.".to_owned()], &shared, 5);
        assert_eq!(
            got.iter().map(Recalled::line).collect::<Vec<_>>(),
            [
                "[local] I prefer tabs.",
                "[shared] Run clippy before every push."
            ]
        );
        assert_eq!(merge_recall(&["a".into(), "b".into()], &shared, 1).len(), 1);
    }
}
