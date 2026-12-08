//! What the message box offers while `@` or `/` is being typed, and what a picked command does.
//!
//! Cursors here count UTF-16 units, as the interface's text does.

use std::sync::Arc;

use serde::Serialize;
use vivianne_core::Thinking;
use vivianne_runtime::mentions::{self, Command, Completer, Pick, Stop};

use super::{Chat, needs_risk_ok};
use crate::chat::models::AGENT_PROVIDER;

/// One thing offered for what is being typed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    /// The heading it goes under.
    pub group: &'static str,
    pub label: String,
    pub detail: String,
    /// The message once it is picked, and where the cursor goes.
    pub text: String,
    pub cursor: usize,
    /// The name to hand to [`Chat::command`], when picking it does something.
    pub command: Option<String>,
}

/// What a command leaves for the interface to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Asked {
    /// The thinking level goes with each message, so the message box keeps it.
    Thinking(Thinking),
    /// Ask, then set full access.
    ConfirmFullAccess,
    PickFiles,
    Export,
    NewThread,
}

/// The byte offset of a UTF-16 offset; the end for one past it.
fn byte_at(text: &str, units: usize) -> usize {
    let mut seen = 0;
    for (at, c) in text.char_indices() {
        if seen >= units {
            return at;
        }
        seen += c.len_utf16();
    }
    text.len()
}

impl Chat {
    /// What to offer for the `@` or `/` ending at the cursor. Looking for files walks the project: not for a thread
    /// that draws.
    #[must_use]
    pub fn suggest(&self, text: &str, cursor: usize) -> Vec<Suggestion> {
        let cursor = byte_at(text, cursor);
        let Some(token) = mentions::token(text, cursor) else {
            return Vec::new();
        };
        let picks = if token.memory {
            self.memory_choices(&token.query)
        } else if token.command {
            self.slash_picks(&token.query)
        } else {
            self.completer().mentions(&token, &Stop::new())
        };
        picks
            .into_iter()
            .map(|pick| {
                let (next, at) = mentions::apply(text, &token, cursor, &pick.insert);
                Suggestion {
                    group: pick.group.title(),
                    cursor: next
                        .get(..at)
                        .map_or(0, |before| before.encode_utf16().count()),
                    text: next,
                    command: pick.command.is_some().then(|| pick.label.clone()),
                    label: pick.label,
                    detail: pick.detail,
                }
            })
            .collect()
    }

    /// What `/mem:` offers: the first words of what memory holds on the typed words, and the words themselves as a
    /// topic. Memory is searched here, off the UI thread, as files are for `@`.
    fn memory_choices(&self, query: &str) -> Vec<Pick> {
        let root = self.workspace.display().to_string();
        let found = crate::services::get()
            .map(|services| {
                let auth = services
                    .events
                    .try_state::<Arc<vivianne_ai::ai::auth::AuthState>>()
                    .map(|state| (*state).clone());
                services
                    .handle()
                    .block_on(vivianne_memory::capture::topic_choices(
                        &root,
                        query,
                        auth.as_ref(),
                    ))
            })
            .unwrap_or_default();
        mentions::memory_picks(query, &found)
    }

    /// The project's files and conversations, looked after between keystrokes.
    fn completer(&self) -> Arc<Completer> {
        let mut state = self.lock();
        let thread = state.session.thread_id().to_owned();
        match &state.completer {
            Some((of, completer)) if *of == thread => completer.clone(),
            _ => {
                let completer = Arc::new(Completer::new(&self.workspace, &thread));
                state.completer = Some((thread, completer.clone()));
                completer
            }
        }
    }

    /// Everything `/` offers: the agent's own commands, as its running session lists them or as it did last time,
    /// then the app's.
    fn slash_picks(&self, query: &str) -> Vec<Pick> {
        let (provider, model) = self.model();
        let mut picks = Vec::new();
        if provider == AGENT_PROVIDER {
            let thread = self.thread_id();
            let live = crate::services::get()
                .and_then(|services| services.acp.session_info(&thread, &model))
                .map(|info| info.commands)
                .filter(|commands| !commands.is_empty());
            let offered = live.unwrap_or_else(|| vivianne_providers::acp::known_commands(&model));
            picks = mentions::agent_commands(query, &offered);
        }
        picks.extend(mentions::commands(query));
        picks
    }

    /// Does what the named command's control does. What is left for the interface comes back.
    pub fn command(&self, name: &str) -> Option<Asked> {
        let command = mentions::commands("")
            .into_iter()
            .find(|pick| pick.label == name)?
            .command?;
        match command {
            Command::Mode(mode) => self.set_mode(mode),
            Command::Sandbox(mode) => {
                let now = self.lock().session.sandbox();
                if now.is_some_and(|now| needs_risk_ok(now, mode)) {
                    return Some(Asked::ConfirmFullAccess);
                }
                self.set_sandbox(mode);
            }
            Command::Thinking(level) => return Some(Asked::Thinking(level)),
            Command::Attach => return Some(Asked::PickFiles),
            Command::Export => return Some(Asked::Export),
            Command::NewThread => return Some(Asked::NewThread),
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_is_found_in_bytes() {
        assert_eq!(byte_at("\u{e9} a", 1), 2);
        assert_eq!(byte_at("\u{1f600}x", 2), 4);
        assert_eq!(byte_at("ab", 9), 2);
    }
}
