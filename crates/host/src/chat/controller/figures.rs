//! The numbers and names beside the message box: the project's branch, what the thread has used, a coding agent's
//! plan limits and how much the chosen model holds.

use std::sync::Arc;

use serde::Serialize;

use super::{Chat, ChatUpdate};
use crate::chat::models::AGENT_PROVIDER;
use crate::chat::usage;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Figures {
    /// The branch the project folder is on.
    pub branch: Option<String>,
    /// What the thread has used, as a line to show; none before its first call.
    pub usage: Option<String>,
    /// A coding agent's plan limits, as it last reported them.
    pub plan: Option<String>,
    /// Tokens the chosen model holds, when its provider says.
    pub context_window: Option<u32>,
}

impl Chat {
    /// Reads them again and sends them. Everything a turn spent was recorded before its events ended, so a reading
    /// after a run sees it.
    pub fn refresh_figures(self: &Arc<Self>) {
        let (folder, thread, selection, context_window) = {
            let state = self.lock();
            (
                self.workspace.display().to_string(),
                state.session.thread_id().to_owned(),
                state.selection.clone(),
                Self::window(&state),
            )
        };
        let chat = self.clone();
        self.runtime.spawn(async move {
            let agent = selection.provider == AGENT_PROVIDER;
            let branch = vivianne_tools::git::summary(&folder)
                .await
                .map(|summary| summary.branch)
                .filter(|branch| !branch.is_empty());
            let total = vivianne_ai::inference::usage_store::thread_total(&thread).await;
            let held = agent
                .then(|| vivianne_providers::acp::context_usage(&thread))
                .flatten()
                .map(|(used, size)| usage::context(used, size));
            chat.tell(ChatUpdate::Figures(Figures {
                branch,
                usage: match (usage::line(&total, agent), held) {
                    (Some(line), Some(held)) => Some(format!("{line} · {held}")),
                    (line, held) => line.or(held),
                },
                plan: agent
                    .then(|| vivianne_providers::acp::limit_line(&selection.model))
                    .flatten(),
                context_window,
            }));
        });
    }
}
