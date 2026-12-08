//! What went wrong with a model call, in the person's words, and what to do about each kind: how many times to try
//! again, how long to wait, and where to go when trying again has not worked.

use std::time::Duration;

use super::backoff::Backoff;
use super::retry::Plan;
use crate::agent::Target;

/// The kinds of failure the person can set a rule for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scenario {
    /// The provider is busy: a rate limit, a 5xx, "overloaded".
    Overloaded,
    /// The connection dropped in the middle of the call.
    ConnectionLost,
    /// The provider took too long to answer.
    Timeout,
    /// Nothing could be reached: no network, no DNS, a refused connection.
    NoConnection,
    /// The plan or credit for this key is used up.
    Quota,
    /// The key was refused, or the provider could not be set up.
    Key,
    /// Anything else, such as a bad request: no model fares better, so there is no rule. The run stops.
    Other,
}

impl Scenario {
    /// The kinds that have a rule, in the order they are listed.
    pub const ALL: [Self; 6] = [
        Self::Overloaded,
        Self::ConnectionLost,
        Self::Timeout,
        Self::NoConnection,
        Self::Quota,
        Self::Key,
    ];

    /// How it is kept in the settings.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Overloaded => "overloaded",
            Self::ConnectionLost => "connection_lost",
            Self::Timeout => "timeout",
            Self::NoConnection => "no_connection",
            Self::Quota => "quota",
            Self::Key => "key",
            Self::Other => "other",
        }
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scenario| scenario.id() == id)
    }

    fn slot(self) -> Option<usize> {
        Self::ALL.iter().position(|scenario| *scenario == self)
    }
}

/// Where to go when a model has failed in this way, after the retries.
#[derive(Debug, Clone)]
pub enum Then {
    /// Give up: the run ends with the error.
    Stop,
    /// The fallback models, in their order.
    Fallbacks,
    /// These models, in this order, instead of the fallbacks.
    Models(Vec<Target>),
}

/// What to do about one kind of failure.
#[derive(Debug, Clone)]
pub struct Rule {
    /// Tries after the first, on the same model.
    pub retries: u32,
    /// The wait before the first retry; each next one waits twice as long.
    pub wait: Duration,
    pub then: Then,
}

/// The most retries a rule may ask for, and the range of its first wait.
pub const MAX_RETRIES: u32 = 8;
pub const WAIT_RANGE: std::ops::RangeInclusive<u64> = 1..=120;
/// The longest one model is tried for in all, waits included, whatever the rule says.
pub const BUDGET: Duration = Duration::from_mins(5);
/// A wait grows by doubling up to this, or to the first wait if that is longer.
const LONGEST_WAIT: Duration = Duration::from_mins(1);

/// The rules for every kind of failure.
#[derive(Debug, Clone)]
pub struct Rules {
    rules: [Rule; 6],
    stop: Rule,
}

impl Rules {
    /// One rule for each of `Scenario::ALL`, in that order.
    #[must_use]
    pub fn new(rules: [Rule; 6]) -> Self {
        Self {
            rules,
            stop: Rule {
                retries: 0,
                wait: Duration::ZERO,
                then: Then::Stop,
            },
        }
    }

    /// The rule for `scenario`; `Other` always stops.
    #[must_use]
    pub fn rule(&self, scenario: Scenario) -> &Rule {
        scenario.slot().map_or(&self.stop, |slot| &self.rules[slot])
    }

    /// How a call that failed this way is to be repeated.
    #[must_use]
    pub fn plan(&self, scenario: Scenario) -> Plan {
        let rule = self.rule(scenario);
        Plan {
            retries: rule.retries.min(MAX_RETRIES),
            backoff: Backoff {
                base: rule.wait,
                cap: LONGEST_WAIT.max(rule.wait),
                jitter: 0.2,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        let rule = |retries| Rule {
            retries,
            wait: Duration::from_secs(2),
            then: Then::Fallbacks,
        };
        Rules::new([rule(1), rule(2), rule(3), rule(4), rule(5), rule(6)])
    }

    #[test]
    fn each_kind_has_its_own_rule_and_other_always_stops() {
        let rules = rules();
        let retries: Vec<u32> = Scenario::ALL
            .into_iter()
            .map(|s| rules.rule(s).retries)
            .collect();
        assert_eq!(retries, [1, 2, 3, 4, 5, 6]);
        assert!(matches!(rules.rule(Scenario::Other).then, Then::Stop));
        assert_eq!(rules.plan(Scenario::Other).retries, 0);
    }

    #[test]
    fn a_rule_that_asks_for_too_many_retries_is_held_to_the_most() {
        let mut one = rules();
        one.rules[0].retries = 1000;
        assert_eq!(one.plan(Scenario::Overloaded).retries, MAX_RETRIES);
    }

    #[test]
    fn the_ids_round_trip_and_other_has_no_rule() {
        for scenario in Scenario::ALL {
            assert_eq!(Scenario::from_id(scenario.id()), Some(scenario));
        }
        assert_eq!(Scenario::from_id("other"), None);
    }
}
