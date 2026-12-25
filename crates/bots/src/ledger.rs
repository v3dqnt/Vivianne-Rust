//! One bot's day, kept on disk so a restart does not start its limits over.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::pacing::{Say, may_speak};
use crate::watch::{Change, Check, Last};

/// How many of a day's messages are remembered, to not say one twice that day.
const REMEMBERED: usize = 100;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Ledger {
    /// Days since the epoch where the person is.
    day: u64,
    steps: u32,
    spoken: u32,
    said: Vec<String>,
    /// Where each check got to. Kept here, apart from the settings, so saving it cannot undo a change to them.
    #[serde(default)]
    checks: BTreeMap<String, Last>,
}

impl Ledger {
    /// A missing file is a new ledger. One that cannot be read is an error, and the bot must not run: its limits
    /// are unknown.
    pub fn load(path: &Path) -> io::Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let part = path.with_extension("part");
        std::fs::write(&part, serde_json::to_vec(self)?)?;
        std::fs::rename(part, path)
    }

    /// A clock that goes backwards does not give the limits back.
    fn turn_to(&mut self, day: u64) {
        if day > self.day {
            self.day = day;
            self.steps = 0;
            self.spoken = 0;
            self.said.clear();
        }
    }

    /// Takes every step left today. Save before running, then [`Ledger::refund`] what was not used: a run that dies
    /// has then spent them all.
    pub fn reserve(&mut self, day: u64, cap: u32) -> u32 {
        self.turn_to(day);
        let left = cap.saturating_sub(self.steps);
        self.steps += left;
        left
    }

    pub fn refund(&mut self, unused: u32) {
        self.steps = self.steps.saturating_sub(unused);
    }

    /// Whether `message` may go out unasked now; if so it is counted.
    pub fn speak(&mut self, day: u64, minute: u32, message: &str, per_day: u32) -> Say {
        self.turn_to(day);
        let repeated = self.said.iter().any(|s| s == message);
        let verdict = may_speak(minute, self.spoken, per_day, repeated);
        if verdict == Say::Now {
            self.spoken += 1;
            self.said.push(message.to_owned());
            if self.said.len() > REMEMBERED {
                self.said.remove(0);
            }
        }
        verdict
    }

    #[must_use]
    pub fn due(&self, check: &Check, now_ms: u64) -> bool {
        self.checks
            .get(&check.key())
            .is_none_or(|last| last.due(check, now_ms))
    }

    /// Records what a check returned (`None` if it failed), and what changed, if anything did.
    pub fn saw(&mut self, check: &Check, result: Option<&str>, now_ms: u64) -> Option<Change> {
        self.checks
            .entry(check.key())
            .or_default()
            .saw(result, now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_spent_until_refunded_and_return_only_the_next_day() {
        let mut ledger = Ledger::default();
        assert_eq!(ledger.reserve(10, 8), 8);
        assert_eq!(ledger.reserve(10, 8), 0);
        ledger.refund(5);
        assert_eq!(ledger.reserve(10, 8), 5);
        assert_eq!(ledger.reserve(9, 8), 0);
        assert_eq!(ledger.reserve(11, 8), 8);
    }

    #[test]
    fn a_message_goes_once_and_a_damaged_file_stops_the_bot() {
        let mut ledger = Ledger::default();
        assert_eq!(ledger.speak(1, 700, "build failed", 3), Say::Now);
        assert_eq!(ledger.speak(1, 700, "build failed", 3), Say::Drop);
        assert_eq!(ledger.speak(2, 700, "build failed", 3), Say::Now);

        let path = std::env::temp_dir().join(format!("viv-ledger-{}", std::process::id()));
        ledger.save(&path).unwrap();
        assert_eq!(Ledger::load(&path).unwrap(), ledger);
        std::fs::write(&path, "not json").unwrap();
        assert!(Ledger::load(&path).is_err());
        std::fs::remove_file(&path).unwrap();
        assert_eq!(Ledger::load(&path).unwrap(), Ledger::default());
    }
}
