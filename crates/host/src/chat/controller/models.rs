//! Which model answers a thread, and handing it to another.

use std::sync::Arc;

use vivianne_providers::env::Selection;
use vivianne_runtime::Agent;

use super::{Chat, ChatUpdate, State};
use crate::chat::items::{Item, NoticeKind};
use crate::chat::models::ModelChoice;
use crate::chat::setup;

const NO_SERVICES: &str = "Coding agents aren't available: the app's services didn't start.";

impl Chat {
    /// What can be picked, once it has been looked up.
    pub fn set_models(&self, mut models: Vec<ModelChoice>) {
        // A coding agent brings its own tools: it is never the Superbot.
        if crate::superbot::is_folder(&self.workspace) {
            models.retain(|model| !model.is_agent());
        }
        let mut state = self.lock();
        state.models = models;
        Self::fit_context(&state);
    }

    #[must_use]
    pub fn models(&self) -> Vec<ModelChoice> {
        self.lock().models.clone()
    }

    /// The provider and model the next message goes to.
    #[must_use]
    pub fn model(&self) -> (String, String) {
        let state = self.lock();
        (
            state.selection.provider.clone(),
            state.selection.model.clone(),
        )
    }

    /// How many tokens the chosen model holds, when its provider says.
    pub(super) fn window(state: &State) -> Option<u32> {
        state
            .models
            .iter()
            .find(|m| m.provider == state.selection.provider && m.id == state.selection.model)
            .and_then(|m| m.context_window)
    }

    /// Tells the agent how large the model's window is, so it condenses before the window fills.
    pub(super) fn fit_context(state: &State) {
        state.session.set_context_window(Self::window(state));
    }

    /// Switches the thread to a listed model; the conversation so far stays. A pick that does not switch says why.
    pub fn select_model(self: &Arc<Self>, provider: &str, id: &str) {
        self.select_model_with(provider, id, None);
    }

    /// Like [`Chat::select_model`]; for a coding agent, `agent_model` is the one of its own models to work with.
    pub fn select_model_with(
        self: &Arc<Self>,
        provider: &str,
        id: &str,
        agent_model: Option<&str>,
    ) {
        let (choice, team, access) = {
            let mut state = self.lock();
            let Some(choice) = state
                .models
                .iter()
                .find(|m| m.provider == provider && m.id == id)
                .cloned()
            else {
                return;
            };
            if state.running {
                self.push(
                    &mut state,
                    Item::Notice(
                        "Wait for the reply to finish before switching models.".to_owned(),
                    ),
                );
                return;
            }
            (choice, state.session.team_wanted(), state.session.access())
        };
        if choice.is_agent() {
            self.use_coding_agent(choice, agent_model.map(str::to_owned));
            return;
        }
        match setup::agent_for(
            &choice.provider,
            &choice.id,
            &self.workspace,
            team,
            Some(access),
        ) {
            Ok(agent) => {
                // The next thread starts on this model.
                crate::saved::ui_state::save_model(&choice.provider, &choice.id);
                self.use_agent(agent, &choice);
            }
            Err(problem) => self.refuse(&format!("Can't use {}: {problem}", choice.name)),
        }
    }

    fn refuse(&self, why: &str) {
        let mut state = self.lock();
        self.push(&mut state, Item::Alert(NoticeKind::Error, why.to_owned()));
    }

    fn now_on(&self, state: &mut State, choice: &ModelChoice) {
        state.selection = Selection {
            provider: choice.provider.clone(),
            model: choice.id.clone(),
        };
        vivianne_telemetry::track(
            "model.switch",
            serde_json::json!({ "provider": choice.provider, "model": choice.id }),
        );
        state.box_.touched = true;
        Self::fit_context(state);
        self.tell(ChatUpdate::Model {
            provider: choice.provider.clone(),
            model: choice.id.clone(),
        });
        self.tell_controls(state);
        self.persist_box(state);
    }

    pub(super) fn use_agent(&self, agent: Agent, choice: &ModelChoice) {
        let mut state = self.lock();
        state.session.switch_agent(agent, choice.context_window);
        state.routed = None;
        self.now_on(&mut state, choice);
        if choice.tools == Some(false) {
            let warning = format!(
                "{} does not list tool calling, so it may not be able to read or change anything here. Pick another model for work in the project.",
                choice.name
            );
            self.push(&mut state, Item::Alert(NoticeKind::Warning, warning));
        }
        if let Err(problem) = vivianne_ai::host::remember_last_model(&choice.provider, &choice.id) {
            self.push(
                &mut state,
                Item::Notice(format!(
                    "Switched, but couldn't remember the choice: {problem}"
                )),
            );
        }
    }

    /// Hands the thread to a coding agent, once it is known to be installed and set up. Nothing is asked of it.
    fn use_coding_agent(self: &Arc<Self>, choice: ModelChoice, model: Option<String>) {
        let Some(services) = crate::services::get() else {
            let mut state = self.lock();
            self.push(&mut state, Item::Notice(NO_SERVICES.to_owned()));
            return;
        };
        let (chat, acp) = (self.clone(), services.acp.clone());
        self.runtime.spawn(async move {
            if let Err(why) = vivianne_providers::acp::usable(&choice.id).await {
                chat.refuse(&format!("Can't use {}: {why} Set it up in Settings, Providers, Coding agents.", choice.name));
                return;
            }
            let thread = {
                let mut state = chat.lock();
                // A run that started while the agent was looked at keeps the model it started on.
                if state.running {
                    return;
                }
                // A coding agent runs its own tools, which nothing here holds to the thread's mode.
                let unheld = match state.session.sandbox() {
                    Some(mode) if mode != vivianne_tools::confinement::SandboxMode::DangerFullAccess => format!(
                        " The {} file access mode does not hold it.",
                        vivianne_tools::confinement::label(mode)
                    ),
                    _ => String::new(),
                };
                state.session.use_harness(&choice.id, acp.clone(), chat.workspace.clone());
                chat.now_on(&mut state, &choice);
                chat.push(&mut state, Item::Notice(format!("{} will work in this project's folder with its own tools, and asks before it acts.{unheld}", choice.name)));
                state.session.thread_id().to_owned()
            };
            // The model asked for is remembered, and applied as its session opens.
            if let Some(model) = model {
                if let Err(why) = acp.set_model(&thread, &choice.id, &model).await {
                    vivianne_core::debuglog::log("app", why);
                }
            }
            // Its process starts now, so the first message doesn't wait for it.
            let folder = chat.workspace.display().to_string();
            acp.prepare(&thread, &choice.id, &folder).await;
        });
    }
}
