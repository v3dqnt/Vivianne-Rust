//! What the Settings pages show from `settings.json` when the dialog opens. The keys and what they mean live in
//! `vivianne_providers::env` and `vivianne_runtime::config`; this file only maps them onto `Values`.

use gpui_kit::component::setting::SettingItem;
use gpui_kit::prelude::*;
use gpui_kit::{App, div};
use serde_json::Value;
use vivianne_runtime::config;
use vivianne_runtime::config::stored::{MAX_ACTIVE_KEY, SHELL_TIMEOUT_KEY};

use crate::values::{FallbackModel, Shared, Values};
use crate::widgets::error_text;

/// Fills the saved values from `settings`. A key that is missing keeps its default.
pub fn apply(v: &mut Values, settings: &Value) {
    crate::memory_embedder::load_engine(settings, v);
    v.retry_transient = vivianne_providers::env::auto_retry_in(settings);
    for limit in &mut v.limits {
        match limit.id.as_str() {
            SHELL_TIMEOUT_KEY => limit.value = config::stored::shell_timeout_in(settings) as f64,
            MAX_ACTIVE_KEY => limit.value = config::stored::max_active_in(settings) as f64,
            _ => {}
        }
    }
    v.fallbacks = vivianne_providers::env::fallbacks_from(settings)
        .into_iter()
        .map(|s| FallbackModel {
            provider: s.provider,
            id: s.model,
        })
        .collect();
}

/// A fallback typed as `provider/model-id`, split at the first slash (model ids may contain slashes). Both parts
/// must be there.
pub fn parse_fallback(text: &str) -> Result<FallbackModel, String> {
    let (provider, id) = text.trim().split_once('/').unwrap_or(("", ""));
    let (provider, id) = (provider.trim(), id.trim());
    if provider.is_empty() || id.is_empty() {
        return Err("Write it as provider/model-id, for example openai/gpt-5-nano.".to_owned());
    }
    Ok(FallbackModel {
        provider: provider.to_owned(),
        id: id.to_owned(),
    })
}

/// Writes one change to `settings.json` in the background. A failure is kept in `Values::save_error`, which the page
/// shows; a success clears it.
pub fn save(cx: &mut App, values: &Shared, change: impl FnOnce(&mut Value) + Send + 'static) {
    save_then(cx, values, change, |_| {});
}

/// [`save`], and `on_saved` runs when the change was written.
pub fn save_then(
    cx: &mut App,
    values: &Shared,
    change: impl FnOnce(&mut Value) + Send + 'static,
    on_saved: impl FnOnce(&mut App) + 'static,
) {
    let values = values.clone();
    crate::backend::run(
        cx,
        async move { vivianne_ai::host::update_settings(change).await },
        move |result, cx| {
            let saved = result.is_ok();
            record_result(&values, result);
            if saved {
                on_saved(cx);
            }
            cx.refresh_windows();
        },
    );
}

/// The last save's failure, as a row of a group; empty when the last save worked.
pub fn error_item(values: &Shared) -> SettingItem {
    let values = values.clone();
    SettingItem::render(move |_options, _window, _cx| {
        let shown = values.borrow().save_error.clone();
        match shown {
            Some(why) => error_text(format!("The setting was not saved: {why}")).into_any_element(),
            None => div().into_any_element(),
        }
    })
}

#[cfg(test)]
#[path = "saved_tests.rs"]
mod tests;

/// Writes a limit as a whole number under `key` in the settings.
pub fn write_limit(settings: &mut Value, key: &str, value: f64) {
    settings[key] = Value::from(value.round().max(0.0) as u64);
}

/// Saves a limit's value under its settings key, in the background.
pub fn save_limit(cx: &mut App, values: &Shared, key: String, value: f64) {
    save(cx, values, move |s| write_limit(s, &key, value));
}

/// Keeps what a save came to: its failure for the page to show, or nothing when it worked.
pub fn record_result(values: &Shared, result: Result<(), String>) {
    values.borrow_mut().save_error = result.err();
}
