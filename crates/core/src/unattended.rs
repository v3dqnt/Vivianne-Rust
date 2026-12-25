//! What a bot may do with nobody watching. Deny by default: a call never waits for an answer, and never goes ahead
//! without one.

use std::collections::BTreeSet;

/// Never for a bot, even if listed. Each one either reaches past the list (a shell, another agent, a program that
/// calls tools), waits for a person, or changes what the bot does next time.
const NEVER: [&str; 17] = [
    "shell",
    "terminal_open",
    "terminal_send",
    "terminal_signal",
    "run_code",
    "task",
    "spawn_thread",
    "message_thread",
    "ask_thread",
    "open_hive",
    "ask",
    "schedule_create",
    "schedule_edit",
    "create_automation",
    "delete_automation",
    "set_automation_enabled",
    "more_tools",
];

/// What becomes of one tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Run,
    /// Goes to the person's "needs you" list and ends the run.
    NeedsYou,
    /// Not something a bot does; asking would not change that.
    Never,
    /// The bot, or every bot, is paused.
    Paused,
    /// Today's steps are used up.
    OutOfSteps,
}

/// One bot's limits for one day.
#[derive(Debug, Clone, Default)]
pub struct Unattended {
    /// Exact tool names the person marked as only reading.
    pub read: BTreeSet<String>,
    pub paused: bool,
    pub steps_left: u32,
}

impl Unattended {
    /// Whether the bot is offered the tool at all.
    #[must_use]
    pub fn offers(&self, tool: &str) -> bool {
        !NEVER.contains(&tool)
    }

    /// Judges a call, and takes a step for one that runs.
    pub fn decide(&mut self, tool: &str) -> Verdict {
        if self.paused {
            Verdict::Paused
        } else if NEVER.contains(&tool) {
            Verdict::Never
        } else if !self.read.contains(tool) {
            Verdict::NeedsYou
        } else if self.steps_left == 0 {
            Verdict::OutOfSteps
        } else {
            self.steps_left -= 1;
            Verdict::Run
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bot(read: &[&str], steps: u32) -> Unattended {
        Unattended {
            read: read.iter().map(|s| (*s).to_owned()).collect(),
            paused: false,
            steps_left: steps,
        }
    }

    #[test]
    fn only_listed_names_run_and_the_rest_wait_for_the_person() {
        let mut b = bot(&["read"], 9);
        assert_eq!(b.decide("read"), Verdict::Run);
        assert_eq!(b.decide("write"), Verdict::NeedsYou);
        assert_eq!(b.decide("Read"), Verdict::NeedsYou);
        assert_eq!(b.decide("mcp__mail__send"), Verdict::NeedsYou);
        assert_eq!(b.steps_left, 8);
    }

    #[test]
    fn listing_a_way_around_the_list_does_not_allow_it() {
        let mut b = bot(&NEVER, 9);
        for tool in NEVER {
            assert_eq!(b.decide(tool), Verdict::Never, "{tool}");
            assert!(!b.offers(tool), "{tool}");
        }
    }

    #[test]
    fn pause_and_the_daily_cap_stop_listed_tools() {
        let mut b = bot(&["read"], 1);
        assert_eq!(b.decide("read"), Verdict::Run);
        assert_eq!(b.decide("read"), Verdict::OutOfSteps);
        b.paused = true;
        assert_eq!(b.decide("read"), Verdict::Paused);
    }
}
