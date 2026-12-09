//! Routing a sent message: with routing on and its tiers set, each message is read (by the sorter the person chose)
//! and answered by the model for how hard it is. Only that turn changes model: the composer keeps showing the person's
//! pick, nothing is saved as their choice, and a thread the person put on a coding agent is never routed. A target may
//! itself be a coding agent (provider `harness`): that turn is handed to it, and the next one comes back.

use std::sync::Arc;
use std::time::Duration;

use vivianne_ai::host::ModelRef;
use vivianne_ai::inference::difficulty::{self, Difficulty, Verdict};
use vivianne_ai::inference::routing::{self, Effort};
use vivianne_core::Thinking;
use vivianne_providers::env::Selection;

use super::super::items::{Item, NoticeKind};
use super::super::models::AGENT_PROVIDER;
use super::super::setup;
use super::{Chat, ChatUpdate, Message, State};

/// The longest a message waits to be sorted; past it, the rules decide.
const SORT_BUDGET: Duration = Duration::from_secs(2);

/// The routing setting, when it routes messages: on, automatic, and at least one tier set.
pub(super) fn wanted(state: &State) -> Option<routing::Config> {
    // A turn routed to a coding agent leaves no own agent; the thread is still routed, not on a coding agent.
    if state.selection.provider == AGENT_PROVIDER
        || (state.session.agent().is_none() && state.routed.is_none())
    {
        return None;
    }
    let config = routing::parse_config(vivianne_ai::host::settings_blocking().get("routing"));
    (config.enabled
        && (config.auto && config.tiers.iter().any(Option::is_some)
            || !config.custom.is_empty()
            || config.auto_thinking))
        .then_some(config)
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

/// What decided this turn's model, for the line in the chat.
struct Decision {
    target: Option<Selection>,
    /// "Hard", or the person's condition that was met.
    why: String,
    by: &'static str,
    /// The thinking this message gets, when routing sets it.
    thinking: Option<Effort>,
}

/// The model for this message, or `None` to stay on the person's pick. The person's own conditions come first, then
/// the tier for how hard it is; a model with no key, or too small for the conversation, is passed over.
async fn decide(config: &routing::Config, text: &str, pick: &Selection, held: u32) -> Decision {
    let mut keyed = std::collections::HashMap::new();
    for model in config
        .tiers
        .iter()
        .flatten()
        .chain(config.quick.iter())
        .chain(config.custom.iter().map(|c| &c.model))
    {
        if !keyed.contains_key(&model.provider) {
            keyed.insert(
                model.provider.clone(),
                model.provider == AGENT_PROVIDER
                    || routing::provider_has_key(&model.provider).await,
            );
        }
    }
    // Room for the conversation and a reply.
    let room = held.saturating_add(held / 5).saturating_add(4_000);
    // A coding agent keeps its own context, so it is not measured against this conversation.
    let usable = |m: &ModelRef| {
        keyed.get(&m.provider).copied().unwrap_or(false)
            && (m.provider == AGENT_PROVIDER || m.context_window >= room)
    };
    let to = |m: &ModelRef| Selection {
        provider: m.provider.clone(),
        model: m.id.clone(),
    };

    let usable_custom: Vec<&routing::Custom> =
        config.custom.iter().filter(|c| usable(&c.model)).collect();
    let conditions: Vec<String> = usable_custom.iter().map(|c| c.when.clone()).collect();
    let met = tokio::time::timeout(
        SORT_BUDGET,
        difficulty::first_met(text, &conditions, config.sorter),
    )
    .await
    .ok()
    .flatten();
    if let Some((at, by)) = met {
        let custom = usable_custom[at];
        let target = to(&custom.model);
        let thinking = custom.thinking.or_else(|| {
            config
                .auto_thinking
                .then(|| difficulty::effort(text, difficulty::rules(text)))
        });
        return Decision {
            target: (target != *pick).then_some(target),
            why: format!("“{}”", custom.when),
            by,
            thinking,
        };
    }

    let verdict = tokio::time::timeout(SORT_BUDGET, difficulty::classify(text, config.sorter))
        .await
        .unwrap_or(Verdict {
            level: difficulty::rules(text),
            by: "rules",
        });
    let default = ModelRef {
        id: pick.model.clone(),
        provider: pick.provider.clone(),
        ..ModelRef::default()
    };
    let thinking = config
        .auto_thinking
        .then(|| difficulty::effort(text, verdict.level));
    // With difficulty off, only the thinking may change: the model stays the person's.
    let chosen = if config.auto {
        routing::choose_tier(config, verdict.level, &default, usable)
    } else {
        default
    };
    let target = to(&chosen);
    Decision {
        target: (target != *pick).then_some(target),
        why: level_name(verdict.level).to_owned(),
        by: verdict.by,
        thinking,
    }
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
        if to.provider == AGENT_PROVIDER {
            let services = crate::services::get().ok_or("The coding agents are not ready yet.")?;
            state
                .session
                .use_harness(&to.model, services.acp.clone(), self.workspace.clone());
            return Ok(());
        }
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
            let Decision {
                target,
                why,
                by,
                thinking,
            } = decide(&config, &message.text, &pick, held).await;
            let mut message = message;
            if let Some(effort) = thinking {
                message.thinking = match effort {
                    Effort::Off => Thinking::Off,
                    Effort::Low => Thinking::Low,
                    Effort::Medium => Thinking::Medium,
                    Effort::High => Thinking::High,
                };
            }
            let mut state = chat.lock();
            state.running = false;
            let now_on = state.routed.clone().unwrap_or_else(|| pick.clone());
            let want = target.clone().unwrap_or_else(|| pick.clone());
            let thought = thinking.map_or(String::new(), |t| {
                format!(" · thinking {}", format!("{t:?}").to_lowercase())
            });
            let said = format!("{why} → {}{thought} · decided by {by}", want.model);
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
