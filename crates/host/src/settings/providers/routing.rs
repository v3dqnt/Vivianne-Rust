//! Cost-aware routing: work nobody reads goes to a cheap model, the chat stays on the one picked.

use std::sync::Mutex;

use serde::Serialize;
use vivianne_ai::ai::model_discovery::DiscoveredModel;
use vivianne_ai::host::ModelRef;
use vivianne_ai::inference::difficulty;
use vivianne_ai::inference::routing::{self, Config, Custom, Effort, Sorter};
use vivianne_ai::providers::Hub;

/// The places a model can be chosen for, as (id, label).
pub const SLOTS: [(&str, &str); 4] = [
    ("quick", "Quick model"),
    ("easy", "Easy: a lookup, a rename, a summary"),
    ("medium", "Medium: a feature or fix in a few files"),
    ("hard", "Hard: design, a subtle bug, many dependent steps"),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Slot {
    pub id: String,
    pub label: String,
    /// `provider/model-id`, when one is chosen.
    pub value: Option<String>,
}

/// A condition the person wrote, as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Condition {
    pub when: String,
    /// `provider/model-id`.
    pub model: String,
    /// "off", "low", "medium" or "high"; none leaves it to automatic reasoning.
    pub thinking: Option<Effort>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Routing {
    pub enabled: bool,
    /// Match the model to how hard the task is.
    pub auto: bool,
    pub slots: Vec<Slot>,
    /// "rules", "laya" or "jev".
    pub sorter: Sorter,
    pub conditions: Vec<Condition>,
    /// Each message's thinking set by how critical it is.
    #[serde(rename = "autoThinking")]
    pub auto_thinking: bool,
}

/// The two sorters that need something set up, as the page shows them. The key itself never comes back.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sorters {
    /// A Jev key is saved in the keychain.
    pub jev_saved: bool,
    /// A Jev key is set by `TYPESAFE_API_KEY` or an older setting.
    pub jev_elsewhere: bool,
    pub laya: vivianne_ai::ai::laya::LayaStatus,
}

/// Where a request would go, for the page's "try a request" box.
#[derive(Debug, Clone, Serialize)]
pub struct Tried {
    /// "easy", "medium" or "hard".
    pub level: &'static str,
    pub by: &'static str,
    /// The person's condition it met, by its place in the list.
    pub condition: Option<usize>,
    /// The slot it goes to: "easy", "medium", "hard", or "custom".
    pub slot: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pickable {
    pub value: String,
    pub label: String,
}

fn token(provider: &str, id: &str) -> String {
    format!("{provider}/{id}")
}

fn chosen<'a>(config: &'a Config, slot: usize) -> Option<&'a ModelRef> {
    match slot {
        0 => config.quick.as_ref(),
        n => config.tiers.get(n - 1).and_then(Option::as_ref),
    }
}

#[must_use]
pub fn view(config: &Config) -> Routing {
    Routing {
        enabled: config.enabled,
        auto: config.auto,
        slots: SLOTS
            .iter()
            .enumerate()
            .map(|(i, (id, label))| Slot {
                id: (*id).to_owned(),
                label: (*label).to_owned(),
                value: chosen(config, i).map(|m| token(&m.provider, &m.id)),
            })
            .collect(),
        sorter: config.sorter,
        conditions: config
            .custom
            .iter()
            .map(|c| Condition {
                when: c.when.clone(),
                model: token(&c.model.provider, &c.model.id),
                thinking: c.thinking,
            })
            .collect(),
        auto_thinking: config.auto_thinking,
    }
}

/// The chat models that can be picked.
#[must_use]
pub fn pickable(models: &[DiscoveredModel]) -> Vec<Pickable> {
    models
        .iter()
        .filter(|m| !m.is_image_model && !m.is_audio_model)
        .map(|m| Pickable {
            value: token(&m.provider, &m.id),
            label: format!("{} ({})", m.name, m.provider),
        })
        .collect()
}

fn model_ref(found: &DiscoveredModel) -> ModelRef {
    let default = ModelRef::default();
    ModelRef {
        id: found.id.clone(),
        name: found.name.clone(),
        api: found.api.clone(),
        provider: found.provider.clone(),
        max_tokens: found.max_output_tokens.unwrap_or(default.max_tokens),
        context_window: found.context_window.unwrap_or(default.context_window),
        ..default
    }
}

/// Turns routing, or matching by difficulty, on or off.
///
/// # Errors
/// A word that names neither switch.
pub fn switch(config: &mut Config, which: &str, on: bool) -> Result<(), String> {
    match which {
        "enabled" => config.enabled = on,
        "auto" => config.auto = on,
        "thinking" => config.auto_thinking = on,
        _ => return Err(format!("There is no routing switch called {which}.")),
    }
    Ok(())
}

/// Puts the model written `provider/model-id` in a slot, or empties the slot.
///
/// # Errors
/// An unknown slot, or a model no provider listed.
pub fn pick(
    config: &mut Config,
    slot: &str,
    value: Option<&str>,
    listed: &[DiscoveredModel],
) -> Result<(), String> {
    let index = SLOTS
        .iter()
        .position(|(id, _)| *id == slot)
        .ok_or_else(|| format!("There is no routing slot called {slot}."))?;
    let model = match value.filter(|v| !v.is_empty()) {
        None => None,
        Some(value) => Some(
            listed
                .iter()
                .find(|m| token(&m.provider, &m.id) == value)
                .map(model_ref)
                .ok_or_else(|| format!("{value} is not a listed model."))?,
        ),
    };
    match index {
        0 => config.quick = model,
        n => config.tiers[n - 1] = model,
    }
    Ok(())
}

async fn config() -> Config {
    routing::parse_config(vivianne_ai::host::read_settings_json().await.get("routing"))
}

pub async fn read() -> Routing {
    view(&config().await)
}

/// What the last [`models`] found, so a pick does not ask every provider again.
static LISTED: Mutex<Vec<DiscoveredModel>> = Mutex::new(Vec::new());

fn listed() -> Vec<DiscoveredModel> {
    LISTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

async fn discover() -> Vec<DiscoveredModel> {
    let found = vivianne_ai::host::discover_models(false).await;
    LISTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone_from(&found);
    found
}

/// Asks the providers with keys which models can be picked.
pub async fn models() -> Vec<Pickable> {
    let mut all = discover().await;
    all.extend(coding_agents().await);
    pickable(&all)
}

/// The coding agents that are set up, as models a job can be routed to (provider `harness`, id the agent's).
async fn coding_agents() -> Vec<DiscoveredModel> {
    super::agents::list()
        .await
        .into_iter()
        .filter(|a| a.ready)
        .map(|a| DiscoveredModel {
            id: a.id,
            name: a.name,
            provider: vivianne_providers::acp::PROVIDER.to_owned(),
            api: "acp".to_owned(),
            context_window: Some(1_000_000),
            ..DiscoveredModel::default()
        })
        .collect()
}

/// # Errors
/// An unknown switch, or a failed write.
pub async fn set_switch(which: &str, on: bool) -> Result<(), String> {
    let which = which.to_owned();
    routing::update_config(move |config| switch(config, &which, on)).await
}

async fn known_models(value: Option<&str>) -> Vec<DiscoveredModel> {
    let mut known = listed();
    if known.is_empty() && value.is_some_and(|v| !v.is_empty()) {
        known = discover().await;
    }
    known.extend(coding_agents().await);
    known
}

/// # Errors
/// An unknown slot or model, or a failed write.
pub async fn set_model(slot: &str, value: Option<&str>) -> Result<(), String> {
    let known = known_models(value).await;
    let (slot, value) = (slot.to_owned(), value.map(str::to_owned));
    routing::update_config(move |config| pick(config, &slot, value.as_deref(), &known)).await
}

/// # Errors
/// A sorter that is not rules, laya or jev, or a failed write.
pub async fn set_sorter(name: &str) -> Result<(), String> {
    let sorter = Sorter::parse(name).ok_or_else(|| format!("There is no sorter called {name}."))?;
    routing::update_config(move |config| {
        config.sorter = sorter;
        Ok(())
    })
    .await
}

/// Puts a condition in place: a new one at the end when `at` is `None`.
///
/// # Errors
/// An empty or overlong condition, too many, an unknown model or place, or a failed write.
pub fn put_condition(
    config: &mut Config,
    at: Option<usize>,
    when: &str,
    value: &str,
    thinking: Option<&str>,
    listed: &[DiscoveredModel],
) -> Result<(), String> {
    let thinking = match thinking.filter(|t| !t.is_empty() && *t != "auto") {
        None => None,
        Some(t) => Some(
            Effort::parse(t).ok_or_else(|| format!("There is no thinking level called {t}."))?,
        ),
    };
    let when = when.trim();
    if when.is_empty() {
        return Err("Write the condition first.".to_owned());
    }
    if when.chars().count() > routing::LONGEST_CONDITION {
        return Err(format!(
            "A condition can be at most {} characters.",
            routing::LONGEST_CONDITION
        ));
    }
    let model = listed
        .iter()
        .find(|m| token(&m.provider, &m.id) == value)
        .map(model_ref)
        .ok_or_else(|| format!("{value} is not a listed model."))?;
    let custom = Custom {
        when: when.to_owned(),
        model,
        thinking,
    };
    match at {
        None if config.custom.len() >= routing::MOST_CUSTOM => Err(format!(
            "There can be at most {} conditions.",
            routing::MOST_CUSTOM
        )),
        None => {
            config.custom.push(custom);
            Ok(())
        }
        Some(i) => match config.custom.get_mut(i) {
            Some(slot) => {
                *slot = custom;
                Ok(())
            }
            None => Err("That condition is gone.".to_owned()),
        },
    }
}

/// # Errors
/// See [`put_condition`].
pub async fn set_condition(
    at: Option<usize>,
    when: &str,
    value: &str,
    thinking: Option<&str>,
) -> Result<(), String> {
    let known = known_models(Some(value)).await;
    let (when, value, thinking) = (
        when.to_owned(),
        value.to_owned(),
        thinking.map(str::to_owned),
    );
    routing::update_config(move |config| {
        put_condition(config, at, &when, &value, thinking.as_deref(), &known)
    })
    .await
}

/// # Errors
/// A condition that is not there, or a failed write.
pub async fn remove_condition(at: usize) -> Result<(), String> {
    routing::update_config(move |config| {
        if at >= config.custom.len() {
            return Err("That condition is gone.".to_owned());
        }
        config.custom.remove(at);
        Ok(())
    })
    .await
}

pub async fn sorters() -> Sorters {
    let saved = vivianne_ai::host::stored_api_key(vivianne_ai::ai::jev::KEY_ID).is_some();
    Sorters {
        jev_saved: saved,
        jev_elsewhere: !saved && vivianne_ai::ai::jev::api_key().await.is_some(),
        laya: vivianne_ai::ai::laya::laya_status().await.unwrap_or(
            vivianne_ai::ai::laya::LayaStatus {
                installed: false,
                enabled: false,
                running: false,
                installing: false,
                progress: None,
                failed: None,
            },
        ),
    }
}

/// Saves the Jev key in the keychain, or removes it when `key` is empty.
///
/// # Errors
/// A key store that refused.
pub async fn set_jev_key(hub: &Hub, key: &str) -> Result<(), String> {
    if key.trim().is_empty() {
        hub.delete_key(vivianne_ai::ai::jev::KEY_ID).await
    } else {
        hub.save_key(vivianne_ai::ai::jev::KEY_ID, key).await
    }
}

/// Starts installing Laya and returns at once; the page reads how it goes from [`sorters`].
pub fn install_laya(runtime: &tokio::runtime::Runtime) {
    runtime.spawn(async {
        let events = vivianne_ai::events::Events::new();
        // A failure is kept for the page, which reads it from `sorters`.
        let _ = vivianne_ai::ai::laya::laya_install(events).await;
    });
}

/// # Errors
/// A failed write.
pub async fn set_laya(on: bool) -> Result<(), String> {
    vivianne_ai::ai::laya::laya_set_enabled(on).await
}

fn level_id(level: difficulty::Difficulty) -> &'static str {
    match level {
        difficulty::Difficulty::Easy => "easy",
        difficulty::Difficulty::Medium => "medium",
        difficulty::Difficulty::Hard => "hard",
    }
}

/// Where `text` would go with the routing as it is saved.
pub async fn try_request(text: &str) -> Tried {
    let config = config().await;
    let conditions: Vec<String> = config.custom.iter().map(|c| c.when.clone()).collect();
    if let Some((at, by)) = difficulty::first_met(text, &conditions, config.sorter).await {
        return Tried {
            level: level_id(difficulty::rules(text)),
            by,
            condition: Some(at),
            slot: "custom",
        };
    }
    let verdict = difficulty::classify(text, config.sorter).await;
    Tried {
        level: level_id(verdict.level),
        by: verdict.by,
        condition: None,
        slot: level_id(verdict.level),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(id: &str) -> DiscoveredModel {
        DiscoveredModel {
            provider: "openai".into(),
            id: id.into(),
            name: id.to_uppercase(),
            api: "openai-completions".into(),
            context_window: Some(1000),
            ..DiscoveredModel::default()
        }
    }

    #[test]
    fn a_listed_model_goes_into_a_slot_and_out_again() {
        let mut config = routing::parse_config(None);
        let models = [found("small")];
        pick(&mut config, "medium", Some("openai/small"), &models).expect("picked");
        assert_eq!(
            config.tiers[1].as_ref().map(|m| m.context_window),
            Some(1000)
        );
        assert_eq!(
            view(&config).slots[2].value.as_deref(),
            Some("openai/small")
        );
        assert!(pick(&mut config, "medium", Some("openai/none"), &models).is_err());
        assert!(pick(&mut config, "huge", None, &models).is_err());
        pick(&mut config, "medium", None, &models).expect("emptied");
        assert!(config.tiers[1].is_none());
    }

    #[test]
    fn switches_are_by_name_and_image_models_are_not_offered() {
        let mut config = routing::parse_config(None);
        switch(&mut config, "enabled", true).expect("on");
        assert!(config.enabled && !config.auto);
        assert!(switch(&mut config, "turbo", true).is_err());
        let mut picture = found("paint");
        picture.is_image_model = true;
        assert_eq!(
            pickable(&[picture, found("small")]),
            [Pickable {
                value: "openai/small".into(),
                label: "SMALL (openai)".into()
            }]
        );
    }

    #[test]
    fn the_persons_conditions_are_added_changed_and_bounded() {
        let mut config = routing::parse_config(None);
        let models = [found("small"), found("big")];
        put_condition(
            &mut config,
            None,
            "  debugging, a stack trace ",
            "openai/small",
            None,
            &models,
        )
        .expect("added");
        assert_eq!(config.custom[0].when, "debugging, a stack trace");
        put_condition(
            &mut config,
            Some(0),
            "qa",
            "openai/big",
            Some("high"),
            &models,
        )
        .expect("changed");
        assert_eq!(config.custom[0].thinking, Some(Effort::High));
        assert!(
            put_condition(
                &mut config,
                Some(0),
                "qa",
                "openai/big",
                Some("huge"),
                &models
            )
            .is_err()
        );
        assert_eq!(view(&config).conditions[0].model, "openai/big");
        assert!(put_condition(&mut config, None, "   ", "openai/big", None, &models).is_err());
        assert!(put_condition(&mut config, None, "x", "openai/none", None, &models).is_err());
        assert!(put_condition(&mut config, Some(5), "x", "openai/big", None, &models).is_err());
        for _ in 1..routing::MOST_CUSTOM {
            put_condition(&mut config, None, "x", "openai/big", None, &models).expect("room");
        }
        assert!(put_condition(&mut config, None, "one more", "openai/big", None, &models).is_err());
    }
}
