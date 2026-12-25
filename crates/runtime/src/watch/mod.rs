//! The watch: a cheap second pair of eyes on a run. It reads what the agent calls, what came back and what it says,
//! and once in a while hands the agent a short nudge: prove a claim, stop repeating a failing step, put back a test it
//! weakened. It never runs tools and never edits; it only adds a reminder to the conversation. System One models answer
//! its questions where they are there and sure (`judge.rs`); the rules in `signals.rs` answer otherwise; every answer
//! can be kept for training (`ledger.rs`). The plan is `docs/plans/intelligence-layer.md`.

pub mod judge;
pub mod keeper;
pub mod ledger;
pub mod signals;

use std::collections::{HashMap, HashSet};

use vivianne_core::{Message, Role, ToolCall};

/// Tools that change files, and tools whose run checks them.
pub const EDITING: [&str; 3] = ["write", "edit", "lsp_edit"];
pub const CHECKING: [&str; 2] = ["shell", "diagnostics"];

static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Whether the watch nudges (the `watchEnabled` setting). Off, only the one reminder about unchecked edits stays,
/// as it was before the watch.
pub fn set_enabled(on: bool) {
    ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

#[must_use]
pub fn on() -> bool {
    enabled()
}

fn enabled() -> bool {
    ON.load(std::sync::atomic::Ordering::Relaxed)
}

/// What System One is asked about a reply at the finish.
pub const CLAIMS_DONE: &str = "Does this reply say the work is finished, fixed or passing?";

/// The most nudges one run gets, so the agent is helped, not nagged.
const MOST_NUDGES: usize = 3;
/// How often the same step may fail before the agent is told it is going round in circles.
const STUCK_AFTER: u32 = 3;

/// What the agent is told, and which check said it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nudge {
    pub check: &'static str,
    pub text: String,
}

/// What the watch knows about one run.
#[derive(Debug, Default)]
pub struct Watch {
    /// Files changed since anything checked them.
    unchecked: bool,
    /// The last check that ran failed.
    check_failed: bool,
    /// A test was weakened and the agent has not been told.
    weakened: Vec<String>,
    /// How often each step failed.
    failures: HashMap<String, u32>,
    /// The checks that already spoke this run: each says its piece once.
    spoke: HashSet<&'static str>,
    /// How many times the unchecked-edits reminder was given this run (the harness's stop gate lets it repeat).
    unchecked_told: u32,
}

impl Watch {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The calls the model asked for, before they run.
    pub fn saw_calls(&mut self, calls: &[ToolCall]) {
        for call in calls {
            if EDITING.contains(&call.name.as_str()) {
                self.unchecked = true;
                if signals::weakens_tests(&call.args) {
                    let path = call.args["path"]
                        .as_str()
                        .or_else(|| call.args["file_path"].as_str())
                        .unwrap_or("a test file");
                    self.weakened.push(path.to_owned());
                }
            } else if CHECKING.contains(&call.name.as_str()) {
                self.unchecked = false;
            }
        }
    }

    /// What came back for `calls`: the tool messages at the end of the history.
    pub fn saw_results(&mut self, calls: &[ToolCall], results: &[Message]) {
        let by_id: HashMap<&str, &ToolCall> = calls.iter().map(|c| (c.id.as_str(), c)).collect();
        for message in results.iter().filter(|m| m.role == Role::Tool) {
            let Some(call) = message.tool_call_id.as_deref().and_then(|id| by_id.get(id)) else {
                continue;
            };
            let failed = message.failed == Some(true);
            if CHECKING.contains(&call.name.as_str()) {
                self.check_failed = failed;
            }
            if failed {
                *self
                    .failures
                    .entry(signals::signature(&call.name, &call.args))
                    .or_default() += 1;
            }
        }
    }

    fn room(&self) -> bool {
        self.spoke.len() < MOST_NUDGES
    }

    fn say(&mut self, check: &'static str, text: String) -> Option<Nudge> {
        if !self.room() || !self.spoke.insert(check) {
            return None;
        }
        Some(Nudge { check, text })
    }

    /// A nudge between steps: a weakened test, or a step failing again and again.
    pub fn between_steps(&mut self) -> Option<Nudge> {
        if !enabled() {
            return None;
        }
        if !self.weakened.is_empty() {
            let files = std::mem::take(&mut self.weakened).join(", ");
            let nudge = self.say(
                "tests-weakened",
                format!("[You removed assertions from or skipped a test in {files}. Do not weaken tests to make a run pass: fix the code, or say plainly why the test was wrong.]"),
            );
            ledger::keep(
                "tests-weakened",
                &files,
                judge::Verdict {
                    yes: true,
                    confidence: 1.0,
                    by: "rules",
                },
                nudge.is_some(),
            );
            if nudge.is_some() {
                return nudge;
            }
        }
        let stuck = self
            .failures
            .iter()
            .find(|(_, n)| **n >= STUCK_AFTER)
            .map(|(s, n)| (s.clone(), *n));
        if let Some((step, times)) = stuck {
            let nudge = self.say(
                "stuck",
                format!("[`{step}` has failed {times} times. Stop retrying it as it is: read the error again, try a different approach, or ask the user.]"),
            );
            ledger::keep(
                "stuck",
                &step,
                judge::Verdict {
                    yes: true,
                    confidence: 1.0,
                    by: "rules",
                },
                nudge.is_some(),
            );
            return nudge;
        }
        None
    }

    /// A nudge when the model says it is finished: files changed and never checked, or a claim the last check
    /// contradicts. With `claims_checked`, the profiler's quality checks judge the claim instead.
    pub async fn at_finish(&mut self, reply: &str, claims_checked: bool) -> Option<Nudge> {
        if self.unchecked {
            let text = "[You changed files and did not check them. Run the tests, the build or diagnostics now, or say plainly that you did not.]".to_owned();
            // Once, as always; the harness's stop gate may allow it again while the edits stay unchecked.
            let again = self.unchecked_told > 0
                && self.unchecked_told <= vivianne_lab::harness().stop_gate.max_nudges;
            let nudge = if again {
                Some(Nudge {
                    check: "unchecked",
                    text,
                })
            } else {
                self.say("unchecked", text)
            };
            if nudge.is_some() {
                self.unchecked_told += 1;
            }
            ledger::keep(
                "unchecked",
                reply,
                judge::Verdict {
                    yes: true,
                    confidence: 1.0,
                    by: "rules",
                },
                nudge.is_some(),
            );
            return nudge;
        }
        if self.check_failed && enabled() && !claims_checked {
            let verdict = judge::yes_no(CLAIMS_DONE, reply, signals::claims_done(reply)).await;
            let nudge = if verdict.yes {
                self.say(
                    "prove-it",
                    "[Your last check failed, but your reply says the work is done. Fix it and run the check again, or say plainly that it still fails.]".to_owned(),
                )
            } else {
                None
            };
            ledger::keep("prove-it", reply, verdict, nudge.is_some());
            return nudge;
        }
        None
    }
}

/// Whether `reply` says the work is done, fixed or passing: System One's answer, or the patterns when it is not
/// there. Kept in the ledger like every judgement.
pub async fn claimed(reply: &str) -> bool {
    let verdict = judge::yes_no(CLAIMS_DONE, reply, signals::claims_done(reply)).await;
    ledger::keep("claims-done", reply, verdict, false);
    verdict.yes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_unchecked_reminder_speaks_once_while_the_stop_gate_is_off() {
        let mut watch = Watch::new();
        watch.unchecked = true;
        assert!(watch.at_finish("done", false).await.is_some());
        assert!(watch.at_finish("done", false).await.is_none());
    }
    use serde_json::json;

    fn call(id: &str, name: &str, args: serde_json::Value) -> ToolCall {
        ToolCall {
            id: id.into(),
            name: name.into(),
            args,
        }
    }

    fn result(id: &str, failed: bool) -> Message {
        let mut m = Message::new(Role::Tool, "out");
        m.tool_call_id = Some(id.into());
        m.failed = Some(failed);
        m
    }

    #[tokio::test]
    async fn a_claim_after_a_failing_check_is_challenged_once_and_a_passing_one_is_left_alone() {
        let mut watch = Watch::new();
        let calls = [call("1", "shell", json!({ "command": "cargo test" }))];
        watch.saw_calls(&calls);
        watch.saw_results(&calls, &[result("1", true)]);
        assert_eq!(
            watch
                .at_finish("Fixed, all tests pass.", false)
                .await
                .map(|n| n.check),
            Some("prove-it")
        );
        assert_eq!(watch.at_finish("Fixed, all tests pass.", false).await, None);

        let mut passing = Watch::new();
        passing.saw_calls(&calls);
        passing.saw_results(&calls, &[result("1", false)]);
        assert_eq!(passing.at_finish("Fixed.", false).await, None);
    }

    #[tokio::test]
    async fn an_edit_never_checked_is_named_at_the_finish() {
        let mut watch = Watch::new();
        watch.saw_calls(&[call(
            "1",
            "write",
            json!({ "path": "a.rs", "content": "x" }),
        )]);
        assert_eq!(
            watch.at_finish("Done.", false).await.map(|n| n.check),
            Some("unchecked")
        );
    }

    #[test]
    fn the_same_failing_step_three_times_is_called_stuck_and_a_weakened_test_comes_first() {
        let mut watch = Watch::new();
        let calls = [call("1", "shell", json!({ "command": "npm test" }))];
        for _ in 0..2 {
            watch.saw_results(&calls, &[result("1", true)]);
            assert_eq!(watch.between_steps(), None);
        }
        watch.saw_calls(&[call(
            "2",
            "edit",
            json!({ "path": "a.test.ts", "old_string": "expect(a)", "new_string": "" }),
        )]);
        watch.saw_results(&calls, &[result("1", true)]);
        assert_eq!(
            watch.between_steps().map(|n| n.check),
            Some("tests-weakened")
        );
        assert_eq!(watch.between_steps().map(|n| n.check), Some("stuck"));
        assert_eq!(watch.between_steps(), None, "each check speaks once");
    }
}
