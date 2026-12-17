//! Request limits: per address, per session, and for the few calls that cost the most. A fixed window of time, counted in
//! memory. A hosted function may run as several instances, each counting on its own, so this slows a flood down and
//! does not replace the host's firewall; the answer says so. Nothing here is stored.

use std::collections::HashMap;
use std::sync::Mutex;

/// The most keys kept at once. Past it, expired windows are dropped, and if that is not enough a key not seen before is
/// refused (a failure it would cause is not counted): bounded memory matters, but clearing every window to make room
/// would hand anyone who can name 20 000 addresses a way to reset the limits on all of them, their own included.
const MAX_KEYS: usize = 20_000;

/// What a check found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allowed,
    /// Too many: try again in this many seconds.
    Wait(u64),
}

#[derive(Debug, Default)]
pub struct Limits {
    windows: Mutex<HashMap<String, (u64, u32)>>,
}

fn seconds_until(start: u64, window_ms: u64, now: u64) -> u64 {
    (start.saturating_add(window_ms).saturating_sub(now))
        .div_ceil(1000)
        .max(1)
}

impl Limits {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, HashMap<String, (u64, u32)>> {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Counts one use of `key`. `Wait` once `limit` uses have been made in the window that began at the first.
    pub fn hit(&self, key: &str, limit: u32, window_ms: u64, now: u64) -> Verdict {
        let mut windows = self.state();
        if windows.len() >= MAX_KEYS && !windows.contains_key(key) {
            windows.retain(|_, (start, _)| start.saturating_add(window_ms) > now);
            if windows.len() >= MAX_KEYS {
                // Full of live windows: wait for the soonest to end, and keep every window as it is.
                let soonest = windows
                    .values()
                    .map(|&(start, _)| start)
                    .min()
                    .unwrap_or(now);
                return Verdict::Wait(seconds_until(soonest, window_ms, now));
            }
        }
        let entry = windows.entry(key.to_owned()).or_insert((now, 0));
        if entry.0.saturating_add(window_ms) <= now {
            *entry = (now, 0);
        }
        if entry.1 >= limit {
            return Verdict::Wait(seconds_until(entry.0, window_ms, now));
        }
        entry.1 += 1;
        Verdict::Allowed
    }

    /// Whether `key` is already over `limit`, without counting a use.
    #[must_use]
    pub fn over(&self, key: &str, limit: u32, window_ms: u64, now: u64) -> Verdict {
        match self.state().get(key) {
            Some(&(start, used)) if start.saturating_add(window_ms) > now && used >= limit => {
                Verdict::Wait(seconds_until(start, window_ms, now))
            }
            _ => Verdict::Allowed,
        }
    }

    /// Counts one use of `key` without ever refusing it (a failure to be remembered, checked with [`Self::over`]).
    pub fn note(&self, key: &str, window_ms: u64, now: u64) {
        let mut windows = self.state();
        if windows.len() >= MAX_KEYS && !windows.contains_key(key) {
            windows.retain(|_, (start, _)| start.saturating_add(window_ms) > now);
            if windows.len() >= MAX_KEYS {
                return;
            }
        }
        let entry = windows.entry(key.to_owned()).or_insert((now, 0));
        if entry.0.saturating_add(window_ms) <= now {
            *entry = (now, 0);
        }
        entry.1 = entry.1.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_allows_its_limit_then_waits_then_opens_again() {
        let limits = Limits::new();
        for _ in 0..3 {
            assert_eq!(limits.hit("a", 3, 60_000, 1_000), Verdict::Allowed);
        }
        assert_eq!(limits.hit("a", 3, 60_000, 1_000), Verdict::Wait(60));
        assert_eq!(limits.hit("a", 3, 60_000, 31_000), Verdict::Wait(30));
        assert_eq!(
            limits.hit("b", 3, 60_000, 31_000),
            Verdict::Allowed,
            "keys are apart"
        );
        assert_eq!(
            limits.hit("a", 3, 60_000, 61_000),
            Verdict::Allowed,
            "a new window"
        );
    }

    #[test]
    fn failures_are_remembered_and_checked_without_being_counted_twice() {
        let limits = Limits::new();
        for _ in 0..2 {
            limits.note("f", 60_000, 0);
        }
        assert_eq!(limits.over("f", 3, 60_000, 1), Verdict::Allowed);
        limits.note("f", 60_000, 2);
        assert_eq!(limits.over("f", 3, 60_000, 3), Verdict::Wait(60));
        assert_eq!(
            limits.over("f", 3, 60_000, 61_000),
            Verdict::Allowed,
            "it ends"
        );
        assert_eq!(limits.over("nobody", 1, 60_000, 0), Verdict::Allowed);
    }

    #[test]
    fn memory_stays_bounded_when_every_request_is_a_new_address() {
        let limits = Limits::new();
        for i in 0..(MAX_KEYS * 2) {
            limits.hit(&format!("ip{i}"), 1, 60_000, 5);
        }
        assert!(limits.state().len() <= MAX_KEYS);
    }

    #[test]
    fn a_flood_of_new_addresses_does_not_reset_anyone_already_limited() {
        let limits = Limits::new();
        assert_eq!(limits.hit("guesser", 1, 60_000, 5), Verdict::Allowed);
        assert!(matches!(
            limits.hit("guesser", 1, 60_000, 6),
            Verdict::Wait(_)
        ));
        for i in 0..(MAX_KEYS * 2) {
            limits.hit(&format!("ip{i}"), 1, 60_000, 7);
        }
        assert!(
            matches!(limits.hit("guesser", 1, 60_000, 8), Verdict::Wait(_)),
            "still limited after the table filled"
        );
        assert!(
            matches!(limits.hit("newcomer", 1, 60_000, 9), Verdict::Wait(_)),
            "a new key waits while the table is full of live windows"
        );
        assert_eq!(
            limits.hit("newcomer", 1, 60_000, 70_000),
            Verdict::Allowed,
            "and is let in once windows end"
        );
    }
}
