//! A coding agent's own models (Sonnet or Opus for Claude Code, and so on). The list is what the agent offered when
//! its session opened, or the last time it ran, so it can be empty until the agent has been used once.

use std::sync::Arc;

use serde::Serialize;
use vivianne_providers::acp::{self, AgentModel};

use super::Chat;
use crate::chat::models::AGENT_PROVIDER;

#[derive(Debug, Clone, Serialize)]
pub struct AgentModelChoice {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentModels {
    /// What the button says.
    pub label: String,
    pub current: Option<String>,
    pub models: Vec<AgentModelChoice>,
}

/// The menu for these models, with the one in use.
#[must_use]
pub fn agent_menu(list: Vec<AgentModel>, current: Option<String>) -> AgentModels {
    let label = current
        .as_ref()
        .and_then(|id| {
            list.iter()
                .find(|model| &model.id == id)
                .map(|model| model.name.clone())
        })
        .or_else(|| current.clone())
        .unwrap_or_else(|| "Default model".to_owned());
    let models = list
        .into_iter()
        .map(|model| AgentModelChoice {
            id: model.id,
            name: model.name,
        })
        .collect();
    AgentModels {
        label,
        current,
        models,
    }
}

impl Chat {
    /// None while Vivianne's own agent answers the thread. Reads the disk when no session is running.
    #[must_use]
    pub fn agent_models(&self) -> Option<AgentModels> {
        let (provider, harness) = self.model();
        if provider != AGENT_PROVIDER {
            return None;
        }
        let thread = self.thread_id();
        let live = crate::services::get()
            .and_then(|services| services.acp.session_info(&thread, &harness));
        let list = live
            .as_ref()
            .map(acp::models_of)
            .filter(|list| !list.is_empty())
            .unwrap_or_else(|| acp::known_models(&harness));
        let current = live
            .as_ref()
            .and_then(acp::current_model_id)
            .or_else(|| acp::preferred_model(&harness));
        Some(agent_menu(list, current))
    }

    /// Switches the coding agent to one of its models, and remembers it for its later sessions.
    pub fn set_agent_model(self: &Arc<Self>, id: &str) {
        let (provider, harness) = self.model();
        let Some(services) = crate::services::get().filter(|_| provider == AGENT_PROVIDER) else {
            return;
        };
        let (acp, thread, id) = (services.acp.clone(), self.thread_id(), id.to_owned());
        self.runtime.spawn(async move {
            if let Err(why) = acp.set_model(&thread, &harness, &id).await {
                vivianne_core::debuglog::log("app", why);
            }
        });
    }
}
