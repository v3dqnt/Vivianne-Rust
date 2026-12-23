//! The two numbers the person sets on the Reliability page: the shell command's default timeout and how many
//! subagents may run at once. Both are read from `settings.json` only (never a repository's `.viv.json`), and a
//! value outside its range is brought into it.

use serde_json::Value;

use super::Origin;

/// `settings.json` key of the shell command's default timeout, in seconds.
pub const SHELL_TIMEOUT_KEY: &str = "shellTimeoutSecs";
/// The range the shell timeout is kept in (the page offers the same range).
pub const SHELL_TIMEOUT_RANGE: (usize, usize) = (5, 600);
pub const DEFAULT_SHELL_TIMEOUT_SECS: usize = 120;

/// `settings.json` key of how many subagents may work at the same time.
pub const MAX_ACTIVE_KEY: &str = "maxActiveSubagents";
/// The range the subagent limit is kept in.
pub const MAX_ACTIVE_RANGE: (usize, usize) = (1, 16);
/// The runtime's built-in limit, used when nothing is saved.
pub const DEFAULT_MAX_ACTIVE_SUBAGENTS: usize = 6;

/// The shell command's default timeout from `settings`.
#[must_use]
pub fn shell_timeout_in(settings: &Value) -> usize {
    within(
        settings,
        SHELL_TIMEOUT_KEY,
        SHELL_TIMEOUT_RANGE,
        DEFAULT_SHELL_TIMEOUT_SECS,
    )
}

/// How many subagents may work at once, from `settings`.
#[must_use]
pub fn max_active_in(settings: &Value) -> usize {
    within(
        settings,
        MAX_ACTIVE_KEY,
        MAX_ACTIVE_RANGE,
        DEFAULT_MAX_ACTIVE_SUBAGENTS,
    )
}

/// The whole number saved under `key`, brought into `range`; the default when nothing usable is saved.
fn within(settings: &Value, key: &str, (low, high): (usize, usize), default: usize) -> usize {
    settings
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .map_or(default, |n| n.clamp(low, high))
}

/// Where a stored value came from: `settings.json` when the key is there, the default otherwise.
#[allow(clippy::must_use_candidate)]
pub fn origin_in(settings: &Value, key: &str) -> Origin {
    if settings.get(key).is_some() {
        Origin::Settings
    } else {
        Origin::Default
    }
}

#[cfg(test)]
#[path = "stored_tests.rs"]
mod tests;
