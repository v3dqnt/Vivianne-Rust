//! Who is here, and the limits that keep a project of many agents inside what Supabase allows (Free: 20 presence
//! messages and 100 messages a second for the whole project). All pure; the clock is passed in (R1.5).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::text::clean;

/// At most one presence update per agent in this many milliseconds.
pub const PRESENCE_EVERY_MS: u64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Idle,
    Working,
    Away,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presence {
    pub agent: String,
    pub member: String,
    pub name: String,
    pub branch: String,
    /// The commit of main this worktree started from.
    pub base: String,
    pub status: Status,
    pub intent: String,
    /// The ids of claims this agent holds.
    pub claims: Vec<String>,
}

impl Presence {
    /// The same record with every text field cleaned, as it is read from the wire.
    #[must_use]
    pub fn cleaned(mut self) -> Self {
        self.name = clean(&self.name, 60);
        self.branch = clean(&self.branch, 100);
        self.base = self
            .base
            .chars()
            .filter(char::is_ascii_hexdigit)
            .take(64)
            .collect();
        self.intent = clean(&self.intent, 200);
        self.claims.truncate(10);
        self
    }
}

/// Decides when a presence update is worth sending: only when something changed, and not more than once in
/// [`PRESENCE_EVERY_MS`].
#[derive(Debug, Default)]
pub struct Throttle {
    last: Option<(u64, Presence)>,
}

impl Throttle {
    pub fn should_send(&mut self, now: u64, next: &Presence) -> bool {
        let send = match &self.last {
            None => true,
            Some((_, sent)) if sent == next => false,
            Some((at, _)) => now.saturating_sub(*at) >= PRESENCE_EVERY_MS,
        };
        if send {
            self.last = Some((now, next.clone()));
        }
        send
    }
}

/// A bucket of permission to send: `burst` at once, then one every `per` milliseconds.
#[derive(Debug, Clone)]
pub struct Bucket {
    burst: f64,
    per_ms: f64,
    held: f64,
    at: u64,
}

impl Bucket {
    #[must_use]
    #[allow(clippy::cast_precision_loss)] // Milliseconds stay far below 2^52.
    pub fn new(burst: u32, per_ms: u64, now: u64) -> Self {
        Self {
            burst: f64::from(burst),
            per_ms: per_ms.max(1) as f64,
            held: f64::from(burst),
            at: now,
        }
    }

    /// The default: 5 at once, then one a second. Ten messages in ten seconds at most, in the long run.
    #[must_use]
    pub fn standard(now: u64) -> Self {
        Self::new(5, 1_000, now)
    }

    #[allow(clippy::cast_precision_loss)] // Milliseconds stay far below 2^52.
    pub fn take(&mut self, now: u64) -> bool {
        let gained = now.saturating_sub(self.at) as f64 / self.per_ms;
        self.held = (self.held + gained).min(self.burst);
        self.at = self.at.max(now);
        if self.held >= 1.0 {
            self.held -= 1.0;
            true
        } else {
            false
        }
    }
}

/// Who is on the channel, as the presence the server relays says. A message's `agent` is looked up here; a message
/// never carries a name of its own.
#[derive(Debug, Default)]
pub struct Roster {
    agents: BTreeMap<String, Presence>,
}

impl Roster {
    pub fn joined(&mut self, presence: Presence) {
        let presence = presence.cleaned();
        self.agents.insert(presence.agent.clone(), presence);
    }

    pub fn left(&mut self, agent: &str) {
        self.agents.remove(agent);
    }

    #[must_use]
    pub fn get(&self, agent: &str) -> Option<&Presence> {
        self.agents.get(agent)
    }

    /// The name to show for `agent`: its member's display name, or a plain "an unknown agent".
    #[must_use]
    pub fn name_of(&self, agent: &str) -> String {
        self.agents
            .get(agent)
            .map_or_else(|| "an unknown agent".to_owned(), |p| p.name.clone())
    }

    pub fn all(&self) -> impl Iterator<Item = &Presence> {
        self.agents.values()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.agents.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.agents.is_empty()
    }

    /// One line for the prompt: how many are here and how many hold something.
    #[must_use]
    pub fn summary(&self, me: &str) -> String {
        let others = self.agents.values().filter(|p| p.agent != me).count();
        let held: usize = self
            .agents
            .values()
            .filter(|p| p.agent != me)
            .map(|p| p.claims.len())
            .sum();
        if others == 0 {
            String::new()
        } else {
            format!("{others} teammates online, {held} areas held")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here(agent: &str, name: &str) -> Presence {
        Presence {
            agent: agent.into(),
            member: format!("m-{agent}"),
            name: name.into(),
            branch: "main".into(),
            base: "abc1234".into(),
            status: Status::Working,
            intent: "auth".into(),
            claims: vec!["c1".into()],
        }
    }

    #[test]
    fn presence_goes_out_when_it_changes_and_not_more_than_every_ten_seconds() {
        let mut gate = Throttle::default();
        let mut now = here("a", "Ann");
        assert!(gate.should_send(0, &now));
        assert!(!gate.should_send(20_000, &now));
        now.intent = "billing".into();
        assert!(!gate.should_send(5_000, &now));
        assert!(gate.should_send(10_000, &now));
    }

    #[test]
    fn a_burst_is_allowed_and_then_the_pace_holds() {
        let mut bucket = Bucket::standard(0);
        assert_eq!((0..7).filter(|_| bucket.take(0)).count(), 5);
        assert!(!bucket.take(500));
        assert!(bucket.take(1_000));
        assert!(!bucket.take(1_000));
        // A long quiet spell refills it to the burst, never beyond.
        assert_eq!((0..8).filter(|_| bucket.take(20_000)).count(), 5);
    }

    #[test]
    fn a_name_comes_from_the_roster_never_from_the_message() {
        let mut roster = Roster::default();
        roster.joined(here("ag-1", "Ann <admin>"));
        assert_eq!(roster.name_of("ag-1"), "Ann \u{2039}admin\u{203a}");
        assert_eq!(roster.name_of("ag-9"), "an unknown agent");
        roster.left("ag-1");
        assert!(roster.is_empty());
    }

    #[test]
    fn the_prompt_line_counts_others_only() {
        let mut roster = Roster::default();
        roster.joined(here("me", "Me"));
        assert_eq!(roster.summary("me"), "");
        roster.joined(here("a", "Ann"));
        roster.joined(here("b", "Bob"));
        assert_eq!(roster.summary("me"), "2 teammates online, 2 areas held");
    }
}
