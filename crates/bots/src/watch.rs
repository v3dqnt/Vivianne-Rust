//! How a bot is proactive: it looks often and speaks rarely. A check is one reading tool with fixed arguments, run
//! without the model. The model is woken only when what it returns has changed, so looking costs no steps.
//! A result that carries the time of the call looks changed every time; give such a check other arguments.

use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// No check runs more often than this, whether or not the last one worked.
pub const SOONEST_MINUTES: u32 = 5;
/// How much of a result is kept to compare against, in bytes.
const KEPT: usize = 8 * 1024;

/// What to look at. Where it got to is kept in the [`Ledger`](crate::Ledger), not here.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Check {
    pub tool: String,
    pub args: Value,
    pub every_minutes: u32,
}

impl Check {
    #[must_use]
    pub fn new(tool: impl Into<String>, args: Value, every_minutes: u32) -> Self {
        Self {
            tool: tool.into(),
            args,
            every_minutes,
        }
    }

    pub(crate) fn key(&self) -> String {
        format!("{} {}", self.tool, self.args)
    }
}

/// What differs, both sides cut to the size kept. Both are outside text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Last {
    tried_ms: u64,
    /// The hash of the whole result, and the start of it. `None` until a look has worked.
    seen: Option<(u64, String)>,
}

impl Last {
    pub(crate) fn due(&self, check: &Check, now_ms: u64) -> bool {
        let every = u64::from(check.every_minutes.max(SOONEST_MINUTES)) * 60_000;
        now_ms.saturating_sub(self.tried_ms) >= every
    }

    /// Records a look. `None` means the call failed: that is never news. The first look that works is the baseline.
    pub(crate) fn saw(&mut self, result: Option<&str>, now_ms: u64) -> Option<Change> {
        self.tried_ms = now_ms;
        let result = result?;
        // ponytail: not a stable hash across Rust releases; at worst an upgrade repeats one notice.
        let mut hasher = DefaultHasher::new();
        result.hash(&mut hasher);
        let hash = hasher.finish();
        let mut end = result.len().min(KEPT);
        while !result.is_char_boundary(end) {
            end -= 1;
        }
        let kept = result[..end].to_owned();
        match self.seen.replace((hash, kept.clone())) {
            Some((old, before)) if old != hash => Some(Change {
                before,
                after: kept,
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_change_after_the_first_look_is_news_and_failures_wait_their_turn() {
        let check = Check::new("mcp__ci__runs", Value::Null, 1);
        let mut last = Last::default();
        let soon = u64::from(SOONEST_MINUTES) * 60_000;
        assert!(last.due(&check, soon));
        assert_eq!(last.saw(None, soon), None);
        assert!(!last.due(&check, soon + 60_000));
        assert_eq!(last.saw(Some("green"), 2 * soon), None);
        assert_eq!(last.saw(Some("green"), 3 * soon), None);
        assert_eq!(last.saw(None, 4 * soon), None);
        let change = last.saw(Some("red"), 5 * soon).unwrap();
        assert_eq!(
            (change.before.as_str(), change.after.as_str()),
            ("green", "red")
        );
    }
}
