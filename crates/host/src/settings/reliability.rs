//! Retries, the models tried when one keeps failing, and the limits on running work. The keys and what they mean live
//! in `vivianne_providers::env` and `vivianne_runtime::config`.

use serde::Serialize;
use serde_json::Value;
use vivianne_providers::env::{self, Selection};
use vivianne_runtime::config::stored::{
    DEFAULT_MAX_ACTIVE_SUBAGENTS, DEFAULT_SHELL_TIMEOUT_SECS, MAX_ACTIVE_KEY, MAX_ACTIVE_RANGE, SHELL_TIMEOUT_KEY,
    SHELL_TIMEOUT_RANGE, max_active_in, shell_timeout_in,
};

const NOT_A_FALLBACK: &str = "Write it as provider/model-id, for example openai/gpt-5-nano.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FallbackModel {
    pub provider: String,
    pub id: String,
}

impl FallbackModel {
    /// How the person typed it: `provider/model-id`.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{}/{}", self.provider, self.id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Limit {
    /// Its key in `settings.json`.
    pub id: String,
    pub label: String,
    pub unit: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub value: f64,
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reliability {
    pub auto_retry: bool,
    pub fallbacks: Vec<FallbackModel>,
    pub limits: Vec<Limit>,
}

/// A fallback typed as `provider/model-id`, split at the first slash (model ids may contain slashes).
///
/// # Errors
/// When either part is missing.
pub fn parse_fallback(text: &str) -> Result<FallbackModel, String> {
    let (provider, id) = text.trim().split_once('/').unwrap_or(("", ""));
    let (provider, id) = (provider.trim(), id.trim());
    if provider.is_empty() || id.is_empty() {
        return Err(NOT_A_FALLBACK.to_owned());
    }
    Ok(FallbackModel { provider: provider.to_owned(), id: id.to_owned() })
}

fn limit(id: &str, label: &str, unit: &str, range: (usize, usize), default: usize, value: usize, hint: &str) -> Limit {
    #[allow(clippy::cast_precision_loss)] // small whole numbers
    let number = |n: usize| n as f64;
    Limit {
        id: id.to_owned(),
        label: label.to_owned(),
        unit: unit.to_owned(),
        min: number(range.0),
        max: number(range.1),
        default: number(default),
        value: number(value),
        hint: hint.to_owned(),
    }
}

/// The limits as `settings` has them; a missing one is at its default.
#[must_use]
pub fn limits_in(settings: &Value) -> Vec<Limit> {
    vec![
        limit(
            SHELL_TIMEOUT_KEY,
            "Shell command timeout",
            "seconds",
            SHELL_TIMEOUT_RANGE,
            DEFAULT_SHELL_TIMEOUT_SECS,
            shell_timeout_in(settings),
            "",
        ),
        limit(
            MAX_ACTIVE_KEY,
            "Subagents at once",
            "agents",
            MAX_ACTIVE_RANGE,
            DEFAULT_MAX_ACTIVE_SUBAGENTS,
            max_active_in(settings),
            "How many subagents may work at the same time. Each is a full agent run, so more of them use more of \
             your plan and your machine.",
        ),
    ]
}

#[must_use]
pub fn fallbacks_in(settings: &Value) -> Vec<FallbackModel> {
    env::fallbacks_from(settings).into_iter().map(|s| FallbackModel { provider: s.provider, id: s.model }).collect()
}

/// Writes the whole fallback list.
pub fn set_fallbacks_in(settings: &mut Value, models: &[FallbackModel]) {
    let chosen: Vec<Selection> =
        models.iter().map(|m| Selection { provider: m.provider.clone(), model: m.id.clone() }).collect();
    env::set_fallbacks_in(settings, &chosen);
}

/// Writes a limit as a whole number under its key.
pub fn write_limit(settings: &mut Value, key: &str, value: f64) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to zero and up first
    let whole = value.round().max(0.0) as u64;
    settings[key] = Value::from(whole);
}

#[must_use]
pub fn read_in(settings: &Value) -> Reliability {
    Reliability {
        auto_retry: env::auto_retry_in(settings),
        fallbacks: fallbacks_in(settings),
        limits: limits_in(settings),
    }
}

#[must_use]
pub fn read() -> Reliability {
    read_in(&super::stored())
}

/// # Errors
/// When it could not be written.
pub async fn set_auto_retry(on: bool) -> Result<(), String> {
    super::save(move |s| env::set_auto_retry_in(s, on)).await
}

/// Adds the model typed to the end of the fallbacks; one already there is not added twice.
///
/// # Errors
/// Text that is not a model, or a failed write.
pub async fn add_fallback(text: &str) -> Result<(), String> {
    let model = parse_fallback(text)?;
    super::save(move |s| {
        let mut list = fallbacks_in(s);
        if !list.contains(&model) {
            list.push(model);
        }
        set_fallbacks_in(s, &list);
    })
    .await
}

/// Takes the fallback at `index` away.
///
/// # Errors
/// When it could not be written.
pub async fn remove_fallback(index: usize) -> Result<(), String> {
    super::save(move |s| {
        let mut list = fallbacks_in(s);
        if index < list.len() {
            list.remove(index);
            set_fallbacks_in(s, &list);
        }
    })
    .await
}

/// Sets a limit, held inside its range.
///
/// # Errors
/// No limit with that key, or a failed write.
pub async fn set_limit(key: &str, value: f64) -> Result<(), String> {
    let known = limits_in(&Value::Null)
        .into_iter()
        .find(|limit| limit.id == key)
        .ok_or_else(|| format!("There is no limit called {key}."))?;
    let value = if value.is_nan() { known.default } else { value.clamp(known.min, known.max) };
    super::save(move |s| write_limit(s, &known.id, value)).await
}
