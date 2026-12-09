//! Routing a sent message: with routing on and its tiers set, each message is read (by the sorter the person chose)
//! and answered by the model for how hard it is. Only that turn changes model: the composer keeps showing the person's
//! pick, nothing is saved as their choice, and a thread on a coding agent is never routed.

use std::sync::Arc;
use std::time::Duration;

use vivianne_ai::host::ModelRef;
use vivianne_ai::inference::difficulty::{self, Difficulty, Verdict};
use vivianne_ai::inference::routing;
use vivianne_providers::env::Selection;

use super::super::items::{Item, NoticeKind};
use super::super::models::AGENT_PROVIDER;
use super::super::setup;
use super::{Chat, ChatUpdate, Message, State};

/// The longest a message waits to be sorted; past it, the rules decide.
const SORT_BUDGET: Duration = Duration::from_secs(2);

/// The routing setting, when it routes messages: on, automatic, and at least one tier set.
pub(super) fn wanted(state: &State) -> Option<routing::Config> {
    if state.selection.provider == AGENT_PROVIDER || state.session.agent().is_none() {
        return None;
    }
    let config = routing::parse_config(vivianne_ai::host::settings_blocking().get("routing"));
    (config.enabled && config.auto && config.tiers.iter().any(Option::is_some)).then_some(config)
}

fn level_name(level: Difficulty) -> &'static str {
    match level {
        Difficulty::Easy => "Easy",
        Difficulty::Medium => "Medium",
        Difficulty::Hard => "Hard",
    }
}

/// About how many tokens the conversation holds, so a model too small for it is passed over.
fn tokens_held(state: &State) -> u32 {
    let chars: usize = state
        .session
        .history()
        .unwrap_or_default()
        .iter()
        .map(|m| m.text.len())
        .sum();
    u32::try_from(chars / 4).unwrap_or(u32::MAX)
}

/// The model for this message, or `None` to stay on the person's pick.
async fn decide(
    config: &routing::Config,
    text: &str,
    pick: &Selection,
    held: u32,
) -> (Option<Selection>, Verdict) {
    let verdict = tokio::time::timeout(SORT_BUDGET, difficulty::classify(text))
        .await
        .unwrap_or(Verdict {
            level: difficulty::rules(text),
            by: "rules",
        });
    let mut keyed = std::collections::HashMap::new();
    for model in config.tiers.iter().flatten().chain(config.quick.iter()) {
        if !keyed.contains_key(&model.provider) {
            keyed.insert(
                model.provider.clone(),
                routing::provider_has_key(&model.provider).await,
            );
        }
    }
    let default = ModelRef {
        id: pick.model.clone(),
        provider: pick.provider.clone(),
        ..ModelRef::default()
    };
    // Room for the conversation and a reply, or the model is skipped like one without a key.
    let room = held.saturating_add(held / 5).saturating_add(4_000);
    let chosen = routing::choose_tier(config, verdict.level, &default, |m| {
        keyed.get(&m.provider).copied().unwrap_or(false) && m.context_window >= room
    });
    let target = Selection {
        provider: chosen.provider,
        model: chosen.id,
    };
    ((target != *pick).then_some(target), verdict)
}

impl Chat {
    /// Puts the person's own pick back, when the last turn was routed elsewhere and this one is not.
    pub(super) fn unroute(self: &Arc<Self>, state: &mut State) {
        if state.routed.is_none() {
            return;
        }
        let pick = state.selection.clone();
        if self.load_model(state, &pick).is_ok() {
            state.routed = None;
        }
    }

    fn load_model(self: &Arc<Self>, state: &mut State, to: &Selection) -> Result<(), String> {
        let agent = setup::agent_for(
            &to.provider,
            &to.model,
            &self.workspace,
            state.session.team_wanted(),
            Some(state.session.access()),
        )?;
        let window = state
            .models
            .iter()
            .find(|m| m.provider == to.provider && m.id == to.model)
            .and_then(|m| m.context_window);
        state.session.switch_agent(agent, window);
        Self::fit_context(state);
        Ok(())
    }

    /// Sorts the message, moves this turn to the model for it, then sends it. The chat counts as running from the
    /// start, so a second message while sorting steers instead of starting another turn.
    pub(super) fn send_routed(
        self: &Arc<Self>,
        mut state: std::sync::MutexGuard<'_, State>,
        config: routing::Config,
        message: Message,
    ) {
        state.running = true;
        self.tell(ChatUpdate::Running(true));
        let pick = state.selection.clone();
        let held = tokens_held(&state);
        drop(state);
        let chat = self.clone();
        self.runtime.spawn(async move {
            let (target, verdict) = decide(&config, &message.text, &pick, held).await;
            let mut state = chat.lock();
            state.running = false;
            let now_on = state.routed.clone().unwrap_or_else(|| pick.clone());
            let want = target.clone().unwrap_or_else(|| pick.clone());
            let said = format!(
                "{} → {} · decided by {}",
                level_name(verdict.level),
                want.model,
                verdict.by
            );
            if want != now_on {
                match chat.load_model(&mut state, &want) {
                    Ok(()) => state.routed = target,
                    Err(why) => {
                        let warning = format!(
                            "Couldn't route to {}: {why}. Staying on {}.",
                            want.model, now_on.model
                        );
                        chat.push(&mut state, Item::Alert(NoticeKind::Warning, warning));
                    }
                }
            }
            chat.push(&mut state, Item::Notice(said));
            match chat.prepare(&mut state, &message) {
                Some(run) => chat.start(state, run),
                None => chat.tell(ChatUpdate::Running(false)),
            }
        });
    }
}
