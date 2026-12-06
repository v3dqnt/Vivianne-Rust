//! Cost-aware routing: work nobody reads goes to a cheap model, the chat stays on the one picked.

use std::sync::Mutex;

use serde::Serialize;
use vivianne_ai::ai::model_discovery::DiscoveredModel;
use vivianne_ai::host::ModelRef;
use vivianne_ai::inference::routing::{self, Config};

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Routing {
    pub enabled: bool,
    /// Match the model to how hard the task is.
    pub auto: bool,
    pub slots: Vec<Slot>,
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
    pickable(&discover().await)
}

/// # Errors
/// An unknown switch, or a failed write.
pub async fn set_switch(which: &str, on: bool) -> Result<(), String> {
    let mut config = config().await;
    switch(&mut config, which, on)?;
    routing::save_config(&config).await
}

/// # Errors
/// An unknown slot or model, or a failed write.
pub async fn set_model(slot: &str, value: Option<&str>) -> Result<(), String> {
    let mut known = listed();
    if known.is_empty() && value.is_some_and(|v| !v.is_empty()) {
        known = discover().await;
    }
    let mut config = config().await;
    pick(&mut config, slot, value, &known)?;
    routing::save_config(&config).await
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
}
