//! The cloud search engine of the Memory page: what it writes to `settings.json` (`memoryEmbedder`), what it reads
//! back, and how a test result is said. The provider list is the one the AI layer accepts.

use serde_json::{Value, json};
use vivianne_ai::ai::embedding::EMBED_PROVIDERS;

use crate::values::Values;

const KEY: &str = "memoryEmbedder";

/// What to keep under `memoryEmbedder` for the page's three fields. `Null` when this computer is preferred and no
/// cloud engine is filled in: there is nothing to keep.
pub fn embedder_value(prefer: &str, provider: &str, model: &str) -> Result<Value, String> {
    let (provider, model) = (provider.trim(), model.trim());
    let prefer = if prefer == "cloud" { "cloud" } else { "local" };
    if prefer == "local" && provider.is_empty() && model.is_empty() {
        return Ok(Value::Null);
    }
    if !EMBED_PROVIDERS.contains(&provider) {
        return Err(format!("The cloud provider must be one of: {}.", EMBED_PROVIDERS.join(", ")));
    }
    if model.is_empty() {
        return Err("Name the cloud model.".to_owned());
    }
    Ok(json!({"provider": provider, "model": model, "prefer": prefer}))
}

/// Puts `value` (from [`embedder_value`]) into the settings, leaving every other key as it is.
pub fn write_engine(settings: &mut Value, value: Value) {
    match settings.as_object_mut() {
        Some(map) if value.is_null() => {
            map.remove(KEY);
        }
        _ => settings[KEY] = value,
    }
}

/// Fills the page's fields from the saved settings.
pub fn load_engine(settings: &Value, v: &mut Values) {
    let text = |name: &str| settings[KEY][name].as_str().unwrap_or_default().to_owned();
    v.cloud_prefer = if text("prefer") == "cloud" { "cloud" } else { "local" }.to_owned();
    v.cloud_provider = text("provider");
    v.cloud_model = text("model");
}

/// A test's report in one sentence.
pub fn describe_test(report: &Value) -> String {
    let ranked = if report["ranksCorrectly"] == true {
        "ranked correctly"
    } else {
        "ranked wrongly"
    };
    format!(
        "{}: {} numbers per text, {} ms, a paraphrase and an unrelated sentence {ranked}.",
        report["model"].as_str().unwrap_or("The engine"),
        report["dimensions"].as_u64().unwrap_or(0),
        report["ms"].as_u64().unwrap_or(0),
    )
}

#[cfg(test)]
#[path = "memory_embedder_tests.rs"]
mod tests;
