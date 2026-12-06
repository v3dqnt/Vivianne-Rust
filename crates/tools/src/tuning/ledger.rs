//! What is known of every mistake a tool's callers have made, so that no mistake is tuned twice. Each one is a
//! signature (tool, class, parameter) with a state:
//!
//! - `Open`: seen, not yet answered.
//! - `Watching`: a patch for it is in use and being judged over the next calls of that tool.
//! - `Fixed`: the patch held for a whole watch. Closed for good: the optimizer is never shown it again. If it comes
//!   back it is a regression, the patch is reverted, and it reopens once. A second return abandons it.
//! - `Rejected`: a patch was refused or failed its watch. It waits out a cooldown and has a few tries in all.
//! - `Abandoned`: given up. Never shown again.
//!
//! The ledger is kept in one file. A file that cannot be read is never taken for an empty one: that would reopen every
//! closed signature, which is the repeat this exists to prevent.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::problems::{Class, Problem};

/// A signature has to be seen this often before it is worth a patch.
pub const MIN_SEEN: u32 = 3;
/// Calls of the tool a patch is watched for.
pub const WATCH_CALLS: u64 = 20;
/// Tries a signature gets in all.
pub const MAX_ATTEMPTS: u8 = 3;
/// A tool is patched at most this often, in seconds.
pub const TOOL_COOLDOWN: u64 = 24 * 3600;
/// How long a rejected signature waits, in seconds.
pub const REJECT_COOLDOWN: u64 = 7 * 24 * 3600;
/// Most signatures kept; the least seen open ones are dropped beyond it.
const MAX_SIGNATURES: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Open,
    Watching,
    Fixed,
    Rejected,
    Abandoned,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub tool: String,
    pub class: Class,
    pub param: String,
    pub seen: u32,
    pub last_seen: u64,
    /// The names and types of the arguments the last time, never their values.
    pub shape: Value,
    pub state: State,
    pub attempts: u8,
    pub reopened: u8,
    pub cooldown_until: u64,
    /// The overlay version in use for it, while `Watching` or `Fixed`.
    pub patch: Option<u32>,
    /// The tool's call count when the patch began.
    pub calls_at_patch: u64,
    /// Times it came back while watched.
    pub recurred: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolStat {
    pub calls: u64,
    pub changed_at: u64,
    /// The tool's own description and parameters as the agent that called it saw them, so a patch is written, and
    /// checked, against the very text its overlay will meet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    pub tools: BTreeMap<String, ToolStat>,
    pub signatures: BTreeMap<String, Entry>,
}

/// What a returning signature asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The patch held for a whole watch.
    Fixed { signature: String },
    /// The patch did not hold: put the tool's previous overlay back.
    Revert { tool: String, signature: String },
}

impl Ledger {
    pub fn count_call(&mut self, tool: &str) {
        self.tools.entry(tool.to_owned()).or_default().calls += 1;
    }

    /// Keeps the definition the tool was called with.
    pub fn keep_base(&mut self, tool: &str, base: &Value) {
        let stat = self.tools.entry(tool.to_owned()).or_default();
        if stat.base.as_ref() != Some(base) {
            stat.base = Some(base.clone());
        }
    }

    /// A person put the tool's text back: what was being watched or counted as fixed for it is theirs to have judged,
    /// so the harness leaves it alone.
    pub fn rejected_by_person(&mut self, tool: &str, now: u64) {
        for entry in self
            .signatures
            .values_mut()
            .filter(|e| e.tool == tool && matches!(e.state, State::Watching | State::Fixed))
        {
            entry.state = State::Rejected;
            entry.patch = None;
            entry.attempts = MAX_ATTEMPTS;
            entry.cooldown_until = now + REJECT_COOLDOWN;
        }
    }

    /// Notes a mistake. A signature that was `Fixed` coming back is a regression: it reopens once and the caller must
    /// revert the tool; a second return abandons it.
    pub fn note(
        &mut self,
        tool: &str,
        problem: &Problem,
        shape: Value,
        now: u64,
    ) -> Option<Verdict> {
        let id = problem.signature(tool);
        let entry = self.signatures.entry(id.clone()).or_insert_with(|| Entry {
            tool: tool.to_owned(),
            class: problem.class,
            param: problem.param.clone(),
            seen: 0,
            last_seen: now,
            shape: Value::Null,
            state: State::Open,
            attempts: 0,
            reopened: 0,
            cooldown_until: 0,
            patch: None,
            calls_at_patch: 0,
            recurred: 0,
        });
        entry.seen = entry.seen.saturating_add(1);
        entry.last_seen = now;
        entry.shape = shape;
        match entry.state {
            State::Watching => {
                entry.recurred += 1;
                // Twice before the watch is over is enough to know.
                (entry.recurred >= 2).then(|| self.revert(&id, now))
            }
            State::Fixed => {
                entry.state = if entry.reopened == 0 {
                    State::Open
                } else {
                    State::Abandoned
                };
                entry.reopened = entry.reopened.saturating_add(1);
                entry.seen = 1;
                Some(Verdict::Revert {
                    tool: tool.to_owned(),
                    signature: id,
                })
            }
            _ => None,
        }
        .inspect(|_| self.trim())
    }

    fn revert(&mut self, id: &str, now: u64) -> Verdict {
        let entry = self.signatures.get_mut(id);
        let tool = entry.as_ref().map(|e| e.tool.clone()).unwrap_or_default();
        if let Some(entry) = entry {
            entry.state = State::Rejected;
            entry.attempts = entry.attempts.saturating_add(1);
            entry.cooldown_until = now + REJECT_COOLDOWN;
            entry.patch = None;
        }
        Verdict::Revert {
            tool,
            signature: id.to_owned(),
        }
    }

    /// The tool and signatures a pass may work on now: open (or rejected and rested) signatures seen often enough, of a
    /// tool that is not being watched and was not changed lately. One tool at a time.
    #[must_use]
    pub fn due(&self, now: u64) -> Option<(String, Vec<String>)> {
        let watching: Vec<&str> = self
            .signatures
            .values()
            .filter(|e| e.state == State::Watching)
            .map(|e| e.tool.as_str())
            .collect();
        let mut by_tool: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (id, entry) in &self.signatures {
            let rested = entry.state == State::Open
                || (entry.state == State::Rejected && now >= entry.cooldown_until);
            let tool_free = !watching.contains(&entry.tool.as_str())
                && now.saturating_sub(self.tools.get(&entry.tool).map_or(0, |t| t.changed_at))
                    >= TOOL_COOLDOWN;
            if rested && tool_free && entry.seen >= MIN_SEEN && entry.attempts < MAX_ATTEMPTS {
                by_tool
                    .entry(entry.tool.as_str())
                    .or_default()
                    .push(id.as_str());
            }
        }
        by_tool.into_iter().next().map(|(tool, ids)| {
            (
                tool.to_owned(),
                ids.into_iter().map(str::to_owned).collect(),
            )
        })
    }

    /// A patch for these signatures is now in use.
    pub fn patched(&mut self, tool: &str, signatures: &[String], version: u32, now: u64) {
        let calls = self.tools.entry(tool.to_owned()).or_default();
        calls.changed_at = now;
        let calls_now = calls.calls;
        for id in signatures {
            if let Some(entry) = self.signatures.get_mut(id) {
                entry.state = State::Watching;
                entry.patch = Some(version);
                entry.calls_at_patch = calls_now;
                entry.recurred = 0;
                entry.attempts = entry.attempts.saturating_add(1);
            }
        }
    }

    /// A patch for these signatures was refused before it was ever used.
    pub fn refused(&mut self, signatures: &[String], now: u64) {
        for id in signatures {
            if let Some(entry) = self.signatures.get_mut(id) {
                entry.state = State::Rejected;
                entry.attempts = entry.attempts.saturating_add(1);
                entry.cooldown_until = now + REJECT_COOLDOWN;
            }
        }
    }

    /// Judges every watch that has run its calls. A signature that did not come back is `Fixed`; one that did is
    /// reverted.
    pub fn settle(&mut self, now: u64) -> Vec<Verdict> {
        let ready: Vec<String> = self
            .signatures
            .iter()
            .filter(|(_, e)| e.state == State::Watching)
            .filter(|(_, e)| {
                self.tools
                    .get(&e.tool)
                    .map_or(0, |t| t.calls)
                    .saturating_sub(e.calls_at_patch)
                    >= WATCH_CALLS
            })
            .map(|(id, _)| id.clone())
            .collect();
        ready
            .into_iter()
            .map(|id| {
                if self.signatures.get(&id).is_some_and(|e| e.recurred == 0) {
                    if let Some(entry) = self.signatures.get_mut(&id) {
                        entry.state = State::Fixed;
                    }
                    Verdict::Fixed { signature: id }
                } else {
                    self.revert(&id, now)
                }
            })
            .collect()
    }

    fn trim(&mut self) {
        while self.signatures.len() > MAX_SIGNATURES {
            let least = self
                .signatures
                .iter()
                .filter(|(_, e)| e.state == State::Open)
                .min_by_key(|(_, e)| (e.seen, e.last_seen))
                .map(|(id, _)| id.clone());
            match least {
                Some(id) => self.signatures.remove(&id),
                None => break,
            };
        }
    }
}

/// A ledger file that could not be read.
#[derive(Debug, PartialEq, Eq)]
pub struct Unreadable(pub String);

/// Reads the ledger at `path`: none yet is an empty one, a file that does not parse is an error and is left as it is.
///
/// # Errors
/// The file exists and cannot be read or understood.
pub fn load(path: &Path) -> Result<Ledger, Unreadable> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|error| Unreadable(format!("{}: {error}", path.display()))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Ledger::default()),
        Err(error) => Err(Unreadable(format!("{}: {error}", path.display()))),
    }
}

/// Writes the ledger, whole or not at all.
///
/// # Errors
/// The file could not be written.
pub fn save(path: &Path, ledger: &Ledger) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let text = serde_json::to_vec_pretty(ledger).map_err(std::io::Error::other)?;
    crate::files::guard::write_atomic_blocking(path, &text)
}

#[cfg(test)]
mod person_tests {
    use super::*;

    #[test]
    fn what_a_person_took_back_is_never_due_again() {
        let mut ledger = Ledger::default();
        let problem = Problem {
            class: Class::UnknownParam,
            param: "file_path".into(),
        };
        for _ in 0..3 {
            ledger.note("read", &problem, Value::Null, 10);
        }
        ledger.patched("read", &[problem.signature("read")], 1, 10);
        assert_eq!(
            ledger.signatures[&problem.signature("read")].state,
            State::Watching
        );
        ledger.rejected_by_person("read", 20);
        assert_eq!(
            ledger.signatures[&problem.signature("read")].state,
            State::Rejected
        );
        assert!(
            ledger.due(20 + 365 * 86_400).is_none(),
            "not even after every cooldown"
        );
        assert!(ledger.settle(20).is_empty());
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn problem() -> Problem {
        Problem {
            class: Class::UnknownParam,
            param: "file".into(),
        }
    }

    fn seen(ledger: &mut Ledger, times: u32, now: u64) {
        for _ in 0..times {
            ledger.note("read", &problem(), json!({ "file": "string" }), now);
        }
    }

    const ID: &str = "read:unknown_param:file";

    #[test]
    fn a_signature_is_due_only_once_seen_often_enough() {
        let mut ledger = Ledger::default();
        seen(&mut ledger, 2, 100);
        assert_eq!(ledger.due(1_000_000), None);
        seen(&mut ledger, 1, 100);
        assert_eq!(
            ledger.due(1_000_000),
            Some(("read".into(), vec![ID.into()]))
        );
    }

    #[test]
    fn a_patch_that_holds_closes_the_signature_for_good() {
        let mut ledger = Ledger::default();
        seen(&mut ledger, 3, 100);
        ledger.patched("read", &[ID.into()], 1, 200);
        assert_eq!(
            ledger.due(10_000_000),
            None,
            "a watched signature is not offered"
        );
        for _ in 0..WATCH_CALLS {
            ledger.count_call("read");
        }
        assert_eq!(
            ledger.settle(300),
            vec![Verdict::Fixed {
                signature: ID.into()
            }]
        );
        assert_eq!(ledger.signatures[ID].state, State::Fixed);
        assert_eq!(
            ledger.due(10_000_000),
            None,
            "a fixed signature is never offered again"
        );
    }

    #[test]
    fn a_fixed_signature_that_returns_is_reverted_and_reopened_once() {
        let mut ledger = Ledger::default();
        seen(&mut ledger, 3, 100);
        ledger.patched("read", &[ID.into()], 1, 200);
        for _ in 0..WATCH_CALLS {
            ledger.count_call("read");
        }
        ledger.settle(300);
        let first = ledger.note("read", &problem(), json!({}), 400);
        assert_eq!(
            first,
            Some(Verdict::Revert {
                tool: "read".into(),
                signature: ID.into()
            })
        );
        assert_eq!(ledger.signatures[ID].state, State::Open);
        // Fixed again, and returning a second time gives it up.
        seen(&mut ledger, 2, 500);
        ledger.patched("read", &[ID.into()], 2, TOOL_COOLDOWN + 600);
        for _ in 0..WATCH_CALLS {
            ledger.count_call("read");
        }
        ledger.settle(TOOL_COOLDOWN + 700);
        ledger.note("read", &problem(), json!({}), TOOL_COOLDOWN + 800);
        assert_eq!(ledger.signatures[ID].state, State::Abandoned);
        assert_eq!(ledger.due(u64::MAX / 2), None);
    }

    #[test]
    fn a_patch_that_does_not_hold_is_reverted_and_rested() {
        let mut ledger = Ledger::default();
        seen(&mut ledger, 3, 100);
        ledger.patched("read", &[ID.into()], 1, 200);
        assert_eq!(ledger.note("read", &problem(), json!({}), 210), None);
        let verdict = ledger.note("read", &problem(), json!({}), 220);
        assert_eq!(
            verdict,
            Some(Verdict::Revert {
                tool: "read".into(),
                signature: ID.into()
            })
        );
        assert_eq!(ledger.signatures[ID].state, State::Rejected);
        assert_eq!(
            ledger.due(300),
            None,
            "it rests first, and the tool was just changed"
        );
        assert!(ledger.due(200 + REJECT_COOLDOWN + TOOL_COOLDOWN).is_some());
    }

    #[test]
    fn a_tool_changed_lately_is_left_alone_and_tries_are_limited() {
        let mut ledger = Ledger::default();
        seen(&mut ledger, 3, 100);
        ledger.tools.entry("read".into()).or_default().changed_at = 1_000;
        assert_eq!(ledger.due(1_000 + TOOL_COOLDOWN - 1), None);
        assert!(ledger.due(1_000 + TOOL_COOLDOWN).is_some());
        ledger.signatures.get_mut(ID).unwrap().attempts = MAX_ATTEMPTS;
        assert_eq!(ledger.due(u64::MAX / 2), None);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_taken_for_an_empty_ledger() {
        let dir =
            std::env::temp_dir().join(format!("viv-ledger-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("ledger.json");
        assert_eq!(load(&file), Ok(Ledger::default()));
        std::fs::write(&file, "{ not json").unwrap();
        assert!(load(&file).is_err());
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "{ not json",
            "left as it was"
        );
        let mut ledger = Ledger::default();
        seen(&mut ledger, 3, 100);
        std::fs::write(&file, "").unwrap();
        save(&file, &ledger).unwrap();
        assert_eq!(load(&file).unwrap(), ledger);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
