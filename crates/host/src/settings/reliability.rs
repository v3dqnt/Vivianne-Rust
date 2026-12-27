//! Retries, the models tried when one keeps failing, and the limits on running work. The keys and what they mean live
//! in `vivianne_providers::env` and `vivianne_runtime::config`.

use serde::Serialize;
use serde_json::Value;
use vivianne_providers::env::{self, Selection};
use vivianne_runtime::config::stored::{
    DEFAULT_MAX_ACTIVE_SUBAGENTS, DEFAULT_SHELL_TIMEOUT_SECS, MAX_ACTIVE_KEY, MAX_ACTIVE_RANGE,
    SHELL_TIMEOUT_KEY, SHELL_TIMEOUT_RANGE, max_active_in, shell_timeout_in,
};
use vivianne_tools::on_demand::Profile;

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
    /// What to do about each kind of failure: tries, waits, and where to go after.
    pub rules: Vec<super::failure_rules::RuleView>,
    pub tool_tuning: bool,
    pub watch: bool,
    pub watch_ledger: bool,
    pub profiler: bool,
    pub archive_old_threads: bool,
    pub reflect_on_use: bool,
    /// The experiment of fewer turns and smaller results in the tools (`economyTools`, off until turned on).
    pub economy_tools: bool,
    /// How many tools the model is shown: `lean`, `standard` or `full` (`toolProfile`).
    pub tool_profile: String,
    pub hivemind: bool,
    pub hivemind_model: String,
    pub hivemind_records: u64,
    pub hivemind_bytes: u64,
    /// The mode new conversations start in (`startMode`).
    pub start_mode: vivianne_core::Mode,
    /// Shrunk conversations whose whole copy is still kept, so they can be put back.
    pub archived: Vec<ArchivedThread>,
    /// The model that writes tool patches, as `provider/id`; empty until one is chosen.
    pub tuning_model: String,
    /// The tools whose description or arguments have been tuned, newest version.
    pub tuned: Vec<TunedTool>,
    pub fallbacks: Vec<FallbackModel>,
    pub limits: Vec<Limit>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchivedThread {
    pub id: String,
    pub title: String,
    pub days_left: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TunedTool {
    pub tool: String,
    pub version: u32,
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
    Ok(FallbackModel {
        provider: provider.to_owned(),
        id: id.to_owned(),
    })
}

fn limit(
    id: &str,
    label: &str,
    unit: &str,
    range: (usize, usize),
    default: usize,
    value: usize,
    hint: &str,
) -> Limit {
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
    env::fallbacks_from(settings)
        .into_iter()
        .map(|s| FallbackModel {
            provider: s.provider,
            id: s.model,
        })
        .collect()
}

/// Writes the whole fallback list.
pub fn set_fallbacks_in(settings: &mut Value, models: &[FallbackModel]) {
    let chosen: Vec<Selection> = models
        .iter()
        .map(|m| Selection {
            provider: m.provider.clone(),
            model: m.id.clone(),
        })
        .collect();
    env::set_fallbacks_in(settings, &chosen);
}

/// Writes a limit as a whole number under its key.
pub fn write_limit(settings: &mut Value, key: &str, value: f64) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // clamped to zero and up first
    let whole = value.round().max(0.0) as u64;
    settings[key] = Value::from(whole);
}

#[must_use]
pub fn read_in(settings: &Value) -> Reliability {
    let (hivemind_records, hivemind_bytes) = vivianne_runtime::hivemind::totals();
    Reliability {
        rules: super::failure_rules::rules_in(settings),
        tool_tuning: env::tool_tuning_in(settings),
        watch: env::watch_in(settings),
        watch_ledger: env::watch_ledger_in(settings),
        profiler: env::profiler_in(settings),
        archive_old_threads: env::archive_old_threads_in(settings),
        reflect_on_use: env::reflect_on_use_in(settings),
        start_mode: crate::app::origins::mode_of(settings),
        economy_tools: settings["economyTools"].as_bool().unwrap_or(false),
        tool_profile: Profile::parse(settings["toolProfile"].as_str().unwrap_or_default())
            .id()
            .to_owned(),
        hivemind: env::hivemind_in(settings),
        hivemind_model: env::hivemind_model_in(settings)
            .map(|m| format!("{}/{}", m.provider, m.model))
            .unwrap_or_default(),
        hivemind_records,
        hivemind_bytes,
        archived: vivianne_runtime::dormant::restorable()
            .into_iter()
            .map(|a| ArchivedThread {
                id: a.id,
                title: a.title,
                days_left: a.days_left,
            })
            .collect(),
        tuning_model: env::tool_tuning_model_in(settings)
            .map(|m| format!("{}/{}", m.provider, m.model))
            .unwrap_or_default(),
        tuned: vivianne_tools::tuning::changes()
            .into_iter()
            .map(|(tool, version)| TunedTool { tool, version })
            .collect(),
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
pub async fn set_watch(on: bool) -> Result<(), String> {
    vivianne_runtime::watch::set_enabled(on);
    super::save(move |s| env::set_watch_in(s, on)).await
}

/// # Errors
/// When it could not be written.
pub async fn set_profiler(on: bool) -> Result<(), String> {
    vivianne_runtime::profiler::set_enabled(on);
    super::save(move |s| env::set_profiler_in(s, on)).await
}

/// # Errors
/// When it could not be written.
pub async fn set_watch_ledger(on: bool) -> Result<(), String> {
    vivianne_runtime::watch::ledger::set_enabled(on);
    super::save(move |s| env::set_watch_ledger_in(s, on)).await
}

/// # Errors
/// When it could not be written.
pub async fn set_tool_tuning(on: bool) -> Result<(), String> {
    super::save(move |s| env::set_tool_tuning_in(s, on)).await
}

/// # Errors
/// When it could not be written.
pub async fn set_archive_old_threads(on: bool) -> Result<(), String> {
    super::save(move |s| env::set_archive_old_threads_in(s, on)).await
}

/// # Errors
/// When it could not be written.
pub async fn set_start_mode(mode: String) -> Result<(), String> {
    serde_json::from_value::<vivianne_core::Mode>(mode.as_str().into())
        .map_err(|_| format!("There is no mode called {mode}."))?;
    super::save(move |s| {
        if let Some(object) = s.as_object_mut() {
            object.insert("startMode".to_owned(), mode.into());
        }
    })
    .await
}

/// # Errors
/// When it could not be written.
pub async fn set_economy_tools(on: bool) -> Result<(), String> {
    super::save(move |s| {
        if let Some(object) = s.as_object_mut() {
            object.insert("economyTools".to_owned(), serde_json::Value::Bool(on));
        }
    })
    .await
}

/// # Errors
/// When it could not be written.
pub async fn set_tool_profile(profile: String) -> Result<(), String> {
    let id = Profile::parse(&profile).id();
    super::save(move |s| {
        if let Some(object) = s.as_object_mut() {
            object.insert("toolProfile".to_owned(), id.into());
        }
    })
    .await
}

/// # Errors
/// When it could not be written.
pub async fn set_reflect_on_use(on: bool) -> Result<(), String> {
    vivianne_tools::reflect::set_enabled(on);
    super::save(move |s| env::set_reflect_on_use_in(s, on)).await
}

/// # Errors
/// When it could not be written.
pub async fn set_hivemind(on: bool) -> Result<(), String> {
    super::save(move |s| env::set_hivemind_in(s, on)).await
}

/// Chooses the model that reconstructs sessions, typed as `provider/model-id`; empty text clears the choice.
///
/// # Errors
/// Text that is not a model, or a failed write.
pub async fn set_hivemind_model(text: &str) -> Result<(), String> {
    let chosen = if text.trim().is_empty() {
        None
    } else {
        let model = parse_fallback(text)?;
        Some(Selection {
            provider: model.provider,
            model: model.id,
        })
    };
    super::save(move |s| env::set_hivemind_model_in(s, chosen.as_ref())).await
}

/// Joins the kept records into one compressed file and returns where it is. Nothing is sent anywhere.
///
/// # Errors
/// There is nothing kept yet, or the file could not be written.
pub fn export_hivemind() -> Result<String, String> {
    let (path, count) = vivianne_runtime::hivemind::export(vivianne_runtime::store::now())?;
    Ok(format!("{count} records in {}", path.display()))
}

/// Chooses the model that writes tool patches, typed as `provider/model-id`; empty text clears the choice.
///
/// # Errors
/// Text that is not a model, or a failed write.
pub async fn set_tool_tuning_model(text: &str) -> Result<(), String> {
    let chosen = if text.trim().is_empty() {
        None
    } else {
        let model = parse_fallback(text)?;
        Some(Selection {
            provider: model.provider,
            model: model.id,
        })
    };
    super::save(move |s| env::set_tool_tuning_model_in(s, chosen.as_ref())).await
}

/// Puts a shrunk conversation back whole.
///
/// # Errors
/// Why it could not be: the copy is gone, the conversation was carried on, or it is in use.
pub fn restore_archived_thread(id: &str) -> Result<(), String> {
    vivianne_runtime::dormant::restore(id)
}

/// Puts a tuned tool's earlier text back.
pub fn revert_tuned_tool(tool: &str) {
    vivianne_tools::tuning::revert_by_person(tool);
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
    let value = if value.is_nan() {
        known.default
    } else {
        value.clamp(known.min, known.max)
    };
    super::save(move |s| write_limit(s, &known.id, value)).await
}
