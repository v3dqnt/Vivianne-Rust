use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use vivianne_core::unattended::{Pause, Unattended};

use crate::pacing::PER_DAY;
use crate::watch::Check;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Bot {
    pub id: String,
    pub name: String,
    pub persona: String,
    /// BCP-47, for example `hi-IN`.
    pub language: String,
    /// The voice it speaks with.
    pub speaker: String,
    pub model: String,
    /// Tools that run unasked.
    pub read_tools: BTreeSet<String>,
    /// Tools it may propose; each use waits for the person.
    pub act_tools: BTreeSet<String>,
    pub daily_steps: u32,
    /// What it keeps an eye on without being asked.
    pub checks: Vec<Check>,
    /// Unprompted messages a day; [`PER_DAY`] if not set.
    pub messages_per_day: Option<u32>,
    /// Whether it may see pictures. Off unless the person turns it on.
    pub vision: bool,
}

impl Bot {
    /// Everything wrong with this definition. A bot with a problem must not run.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        let plain = |id: &str| {
            !id.is_empty()
                && id.len() <= 64
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        };
        if !plain(&self.id) {
            found.push("the id must be letters, digits, - or _".to_owned());
        }
        if self.model.is_empty() {
            found.push("no model is chosen".to_owned());
        }
        for tool in self.read_tools.iter().chain(&self.act_tools) {
            if !Unattended::can_use(tool) {
                found.push(format!("`{tool}` cannot be given to a bot"));
            }
        }
        for tool in self.read_tools.intersection(&self.act_tools) {
            found.push(format!("`{tool}` is marked both as reading and as acting"));
        }
        for check in &self.checks {
            // A check runs with nobody deciding, so only a reading tool of this bot's.
            if !self.read_tools.contains(&check.tool) {
                found.push(format!(
                    "`{}` is checked but not marked as reading",
                    check.tool
                ));
            }
        }
        found
    }

    #[must_use]
    pub fn per_day(&self) -> u32 {
        self.messages_per_day.unwrap_or(PER_DAY)
    }

    /// The limits for one run with `steps_left` of today's steps. `pause` is asked as the run goes, so give it
    /// [`paused`] rather than an answer taken earlier.
    #[must_use]
    pub fn policy(&self, steps_left: u32, pause: Pause) -> Unattended {
        let mut policy =
            Unattended::new(self.read_tools.clone(), self.act_tools.clone(), steps_left);
        policy.pause = pause;
        policy.vision = self.vision;
        policy
    }
}

/// Whether bot `id` is stopped: by the file for every bot, or its own. Files, so any process can flip them and saving
/// a bot's settings cannot undo it.
#[must_use]
pub fn paused(folder: &Path, id: &str) -> bool {
    // Not being able to tell counts as paused.
    let there = |name: String| folder.join(name).try_exists().unwrap_or(true);
    there("paused".to_owned()) || there(format!("paused-{id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bot_given_a_tool_it_cannot_have_is_refused() {
        let mut bot = Bot {
            id: "news".into(),
            model: "sarvam-105b".into(),
            read_tools: ["mcp__mail__list".to_owned()].into(),
            ..Bot::default()
        };
        assert!(bot.problems().is_empty());
        bot.read_tools.insert("read".into());
        bot.act_tools.insert("shell".into());
        bot.id = "../x".into();
        bot.checks
            .push(Check::new("mcp__mail__send", serde_json::Value::Null, 30));
        assert_eq!(bot.problems().len(), 4);
    }

    #[test]
    fn a_pause_file_stops_one_bot_or_all() {
        let folder = std::env::temp_dir().join(format!("viv-pause-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(!paused(&folder, "news"));
        std::fs::write(folder.join("paused-news"), "").unwrap();
        assert!(paused(&folder, "news") && !paused(&folder, "mail"));
        std::fs::write(folder.join("paused"), "").unwrap();
        assert!(paused(&folder, "mail"));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
