//! Calls a bot wants to make and may not until the person says so. Approval is for that one stored call, once.
//! Nothing a bot reads is an approval: only [`Waiting::approve`] with the owner's own account gives one.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How long a question stays open.
pub const OPEN_MS: u64 = 24 * 60 * 60 * 1000;
/// The most open questions; past it the oldest goes unanswered.
const MOST: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Needs {
    pub id: u64,
    pub bot: String,
    pub tool: String,
    pub args: Value,
    pub asked_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Waiting {
    next: u64,
    items: Vec<Needs>,
}

impl Waiting {
    pub fn ask(&mut self, bot: &str, tool: &str, args: Value, now_ms: u64) -> u64 {
        self.next += 1;
        self.items.push(Needs {
            id: self.next,
            bot: bot.to_owned(),
            tool: tool.to_owned(),
            args,
            asked_ms: now_ms,
        });
        if self.items.len() > MOST {
            self.items.remove(0);
        }
        self.next
    }

    #[must_use]
    pub fn open(&self) -> &[Needs] {
        &self.items
    }

    /// The call to run, if `by` is the owner and the question is still open. It is gone afterwards.
    /// `by` must come from the channel's own sign-in, never from text in a message.
    pub fn approve(&mut self, id: u64, by: &str, owner: &str, now_ms: u64) -> Option<Needs> {
        if owner.is_empty() || by != owner {
            return None;
        }
        let at = self.items.iter().position(|n| n.id == id)?;
        let item = self.items.remove(at);
        (now_ms.saturating_sub(item.asked_ms) <= OPEN_MS).then_some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_owner_approves_and_only_once_in_time() {
        let mut waiting = Waiting::default();
        let id = waiting.ask("news", "mcp__mail__send", json!({"to": "a"}), 0);
        assert!(waiting.approve(id, "someone", "me", 1).is_none());
        assert!(waiting.approve(id, "", "", 1).is_none());
        assert_eq!(waiting.approve(id, "me", "me", 1).unwrap().args["to"], "a");
        assert!(waiting.approve(id, "me", "me", 1).is_none());

        let late = waiting.ask("news", "mcp__mail__send", json!({}), 0);
        assert!(waiting.approve(late, "me", "me", OPEN_MS + 1).is_none());
        assert!(waiting.open().is_empty());
    }
}
