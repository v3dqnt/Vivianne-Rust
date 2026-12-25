//! What a bot may do with nobody watching. Deny by default: only tools of the person's own MCP connectors, only the
//! ones the bot was given, and a call never waits for an answer or goes ahead without one.
//!
//! No built-in tool is allowed: they read files, run commands, spend money or change what runs next. The browser and
//! desktop connectors are refused too.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::Value;

/// What becomes of one tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Run,
    /// Goes to the person's "needs you" list and ends the run.
    NeedsYou,
    /// Not one of this bot's tools. The run goes on.
    Refused,
    /// The bot, or every bot, is paused. Ends the run.
    Paused,
    /// Today's steps are used up. Ends the run.
    OutOfSteps,
}

/// Why a run ended early, and the call that ended it (`tool` is empty when no call did).
#[derive(Debug, Clone, PartialEq)]
pub struct Halt {
    pub verdict: Verdict,
    pub tool: String,
    pub args: Value,
}

/// The pause switch, asked before every model request and tool call.
#[derive(Clone)]
pub struct Pause(Arc<dyn Fn() -> bool + Send + Sync>);

impl Pause {
    pub fn when(paused: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self(Arc::new(paused))
    }
}

impl Default for Pause {
    fn default() -> Self {
        Self::when(|| false)
    }
}

impl std::fmt::Debug for Pause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pause")
    }
}

/// One bot's limits for one run.
#[derive(Debug, Clone, Default)]
pub struct Unattended {
    /// Tools that run, because the person marked them as only reading.
    pub read: BTreeSet<String>,
    /// Tools the bot may propose. Each proposal waits for the person.
    pub act: BTreeSet<String>,
    pub pause: Pause,
    /// Model requests left today: what a bot spends.
    pub steps_left: u32,
    /// Whether pictures may reach the model.
    pub vision: bool,
    halt: Option<Halt>,
}

impl Unattended {
    #[must_use]
    pub fn new(read: BTreeSet<String>, act: BTreeSet<String>, steps_left: u32) -> Self {
        Self {
            read,
            act,
            steps_left,
            ..Self::default()
        }
    }

    /// Whether `tool` may be given to a bot at all.
    #[must_use]
    pub fn can_use(tool: &str) -> bool {
        tool.starts_with("mcp__")
            && !tool.starts_with("mcp__browser__")
            && !tool.starts_with("mcp__computer__")
    }

    /// Whether the bot is offered the tool at all.
    #[must_use]
    pub fn offers(&self, tool: &str) -> bool {
        Self::can_use(tool) && (self.read.contains(tool) || self.act.contains(tool))
    }

    /// Why the run must end, once it must.
    #[must_use]
    pub fn halted(&self) -> Option<&Halt> {
        self.halt.as_ref()
    }

    /// Ends the run. The first reason stands.
    pub fn halt(&mut self, verdict: Verdict, tool: &str, args: &Value) {
        self.halt.get_or_insert_with(|| Halt {
            verdict,
            tool: tool.to_owned(),
            args: args.clone(),
        });
    }

    /// Whether the run is over, noticing a pause.
    pub fn stopped(&mut self) -> bool {
        if (self.pause.0)() {
            self.halt(Verdict::Paused, "", &Value::Null);
        }
        self.halt.is_some()
    }

    /// Takes a step for one model request. `false` if it must not be made.
    pub fn take_step(&mut self) -> bool {
        if self.stopped() {
            return false;
        }
        if self.steps_left == 0 {
            self.halt(Verdict::OutOfSteps, "", &Value::Null);
            return false;
        }
        self.steps_left -= 1;
        true
    }

    fn look(&self, tool: &str) -> Verdict {
        if !self.offers(tool) {
            Verdict::Refused
        } else if self.act.contains(tool) || !self.read.contains(tool) {
            Verdict::NeedsYou
        } else {
            Verdict::Run
        }
    }

    /// Judges a whole batch before any of it runs: if one call ends the run, none of the others run either.
    pub fn admit(&mut self, calls: &[(&str, &Value)]) -> Vec<Verdict> {
        let held = calls
            .iter()
            .find(|(tool, _)| self.look(tool) == Verdict::NeedsYou);
        if let (false, Some((tool, args))) = (self.stopped(), held) {
            self.halt(Verdict::NeedsYou, tool, args);
        }
        match &self.halt {
            Some(halt) => vec![halt.verdict; calls.len()],
            None => calls.iter().map(|(tool, _)| self.look(tool)).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn bot(read: &[&str], act: &[&str], steps: u32) -> Unattended {
        let set = |names: &[&str]| names.iter().map(|s| (*s).to_owned()).collect();
        Unattended::new(set(read), set(act), steps)
    }

    fn admit(bot: &mut Unattended, tools: &[&str]) -> Vec<Verdict> {
        let args = json!({});
        bot.admit(&tools.iter().map(|t| (*t, &args)).collect::<Vec<_>>())
    }

    const LIST: &str = "mcp__mail__list";
    const SEND: &str = "mcp__mail__send";

    #[test]
    fn only_listed_connector_tools_are_offered_and_run() {
        let mut b = bot(&[LIST], &[], 9);
        assert_eq!(
            admit(&mut b, &[LIST, "read", "mcp__mail__List", SEND]),
            [
                Verdict::Run,
                Verdict::Refused,
                Verdict::Refused,
                Verdict::Refused
            ]
        );
        assert!(b.halted().is_none());
    }

    #[test]
    fn no_built_in_browser_or_desktop_tool_can_be_given() {
        for tool in [
            "read",
            "shell",
            "task",
            "fetch",
            "mcp__browser__agent_browser_open",
            "mcp__computer__desktop_click",
        ] {
            let mut b = bot(&[tool], &[tool], 9);
            assert!(!b.offers(tool), "{tool}");
            assert_eq!(admit(&mut b, &[tool]), [Verdict::Refused], "{tool}");
        }
    }

    #[test]
    fn one_call_that_needs_the_person_stops_the_whole_batch_and_the_run() {
        let mut b = bot(&[LIST], &[SEND], 9);
        assert_eq!(admit(&mut b, &[LIST, SEND, LIST]), [Verdict::NeedsYou; 3]);
        assert_eq!(b.halted().unwrap().tool, SEND);
        assert!(!b.take_step());
    }

    #[test]
    fn pause_and_the_daily_cap_end_the_run() {
        let mut b = bot(&[LIST], &[], 1);
        assert!(b.take_step());
        assert!(!b.take_step());
        assert_eq!(b.halted().unwrap().verdict, Verdict::OutOfSteps);

        let mut b = bot(&[LIST], &[], 5);
        b.pause = Pause::when(|| true);
        assert_eq!(admit(&mut b, &[LIST]), [Verdict::Paused]);
        assert_eq!(b.steps_left, 5);
    }
}
