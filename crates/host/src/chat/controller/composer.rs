//! The message box between launches: what was typed and not sent, the thinking level, the approval mode and the model,
//! kept for each thread (`saved::composer`). The interface says what was typed and its thinking level, because only it
//! knows them; the mode and the model are the thread's own, so a change to either is kept as it happens.
//!
//! A thread whose box was never touched and holds no text keeps no file.

use std::sync::Arc;

use serde::Serialize;
use vivianne_core::Thinking;

use super::{Chat, State};
use crate::chat::setup;
use crate::saved::composer::{self, Composer};

/// What the box is holding now, as far as Rust has been told.
#[derive(Debug, Default)]
pub(super) struct Held {
    draft: String,
    thinking: Thinking,
    /// The person has set the mode, the model or the thinking, so these are theirs and worth keeping.
    pub(super) touched: bool,
}

/// What the interface puts back in the box.
#[derive(Debug, Serialize)]
pub struct Restored {
    pub draft: String,
    pub thinking: Option<Thinking>,
}

impl Chat {
    /// Written whenever any of the box changes. Nothing is written for a box that was never touched.
    pub(super) fn persist_box(&self, state: &State) {
        let held = &state.box_;
        let id = state.session.thread_id();
        let ours = state.session.agent().is_some();
        if !held.touched && held.draft.is_empty() {
            composer::forget(id);
            return;
        }
        composer::save(
            id,
            Composer {
                draft: held.draft.clone(),
                thinking: Some(held.thinking),
                mode: Some(state.mode),
                // A coding agent's own model is not a provider's: it is chosen again from its own list.
                provider: ours.then(|| state.selection.provider.clone()),
                model: ours.then(|| state.selection.model.clone()),
                workspace: Some(self.workspace.display().to_string()),
                ..Composer::default()
            },
        );
    }

    /// The text in the box and the thinking level, from the interface, a moment after they last changed. An empty text
    /// clears what was kept, so a sent message does not come back.
    pub fn remember_composer(&self, draft: &str, thinking: Thinking, chose_thinking: bool) {
        let mut state = self.lock();
        state.box_.draft = draft.chars().take(composer::MAX_DRAFT).collect();
        state.box_.thinking = thinking;
        if chose_thinking {
            state.box_.touched = true;
        }
        self.persist_box(&state);
    }

    /// Puts the thread's box back as it was left: the mode and the model are set here, and the text and thinking level
    /// are handed to the interface. A model that cannot be used now (its provider has no key any more) is left
    /// as the thread started, and says nothing: the person picks another when they want one.
    pub fn restore_composer(self: &Arc<Self>) -> Restored {
        let id = self.thread_id();
        let none = Restored {
            draft: String::new(),
            thinking: None,
        };
        let Some(saved) = composer::load(&id) else {
            return none;
        };
        {
            let mut state = self.lock();
            if state.running {
                return none;
            }
            // First, because setting the mode below saves the box: with an empty draft here, the saved one is lost.
            state.box_.draft.clone_from(&saved.draft);
            if let Some(thinking) = saved.thinking {
                state.box_.thinking = thinking;
            }
        }
        if let Some(mode) = saved.mode {
            if mode != self.lock().mode {
                self.set_mode(mode);
            }
        }
        if let (Some(provider), Some(model)) = (&saved.provider, &saved.model) {
            self.restore_model(provider, model);
        }
        let mut state = self.lock();
        state.box_.touched = saved.mode.is_some() || saved.thinking.is_some();
        Restored {
            draft: saved.draft,
            thinking: saved.thinking,
        }
    }

    /// Takes the id of an unsent thread whose draft was left, so its box can be put back.
    pub(crate) fn adopt_thread(&self, id: String) {
        let mut state = self.lock();
        if !state.running && state.items.is_empty() {
            state.session.restore(id, Vec::new());
        }
    }

    /// Switches to the saved model without asking, without telling anyone it was a choice, and without making it the
    /// model new threads start on.
    fn restore_model(self: &Arc<Self>, provider: &str, id: &str) {
        let (team, access) = {
            let state = self.lock();
            let same = state.selection.provider == provider && state.selection.model == id;
            if same || state.running || provider == super::super::models::AGENT_PROVIDER {
                return;
            }
            (state.session.team_wanted(), state.session.access())
        };
        match setup::agent_for(provider, id, &self.workspace, team, Some(access)) {
            Ok(agent) => {
                let mut state = self.lock();
                state.session.switch_agent(agent, None);
                state.routed = None;
                state.selection = vivianne_providers::env::Selection {
                    provider: provider.to_owned(),
                    model: id.to_owned(),
                };
                Self::fit_context(&state);
                self.tell(super::ChatUpdate::Model {
                    provider: provider.to_owned(),
                    model: id.to_owned(),
                });
                self.tell_controls(&state);
            }
            Err(why) => {
                vivianne_core::debuglog::log("app", format!("saved model not restored: {why}"))
            }
        }
    }
}
