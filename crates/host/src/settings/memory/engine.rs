//! The cloud search engine memory can be searched with (`memoryEmbedder` in `settings.json`).

use serde::Serialize;
use serde_json::{Value, json};
use vivianne_ai::ai::embedding::{self, EMBED_PROVIDERS};

const KEY: &str = "memoryEmbedder";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Engine {
    /// `local` or `cloud`.
    pub prefer: String,
    pub provider: String,
    pub model: String,
    /// The providers a cloud engine can come from.
    pub providers: Vec<String>,
}

#[must_use]
pub fn engine_in(settings: &Value) -> Engine {
    let text = |name: &str| settings[KEY][name].as_str().unwrap_or_default().to_owned();
    Engine {
        prefer: if text("prefer") == "cloud" {
            "cloud"
        } else {
            "local"
        }
        .to_owned(),
        provider: text("provider"),
        model: text("model"),
        providers: EMBED_PROVIDERS.iter().map(|p| (*p).to_owned()).collect(),
    }
}

#[must_use]
pub fn read() -> Engine {
    engine_in(&super::super::stored())
}

/// What to keep for the three fields. `Null` when this computer is preferred and no cloud engine is filled in.
///
/// # Errors
/// A provider that cannot do this, or no model.
pub fn embedder_value(prefer: &str, provider: &str, model: &str) -> Result<Value, String> {
    let (provider, model) = (provider.trim(), model.trim());
    let prefer = if prefer == "cloud" { "cloud" } else { "local" };
    if prefer == "local" && provider.is_empty() && model.is_empty() {
        return Ok(Value::Null);
    }
    if !EMBED_PROVIDERS.contains(&provider) {
        return Err(format!(
            "The cloud provider must be one of: {}.",
            EMBED_PROVIDERS.join(", ")
        ));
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

/// A test's report in one sentence.
#[must_use]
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

/// Saves the engine and has memory use it; says what it is searched with.
///
/// # Errors
/// Fields that name no engine, a failed write, or an engine that could not be started.
pub async fn save(prefer: &str, provider: &str, model: &str) -> Result<String, String> {
    let value = embedder_value(prefer, provider, model)?;
    super::super::save(move |s| write_engine(s, value))
        .await
        .map_err(|why| format!("The engine was not saved: {why}"))?;
    let model = embedding::embedder_refresh()
        .await
        .map_err(|why| format!("The engine was not saved: {why}"))?;
    if let Some(services) = crate::services::get() {
        vivianne_ai::host::reembed_everywhere(&services.events);
    }
    Ok(format!("Saved. Memory is searched with {model}."))
}

/// Tries the saved engine on real text and says what it measured.
///
/// # Errors
/// Why it could not be tried.
pub async fn test() -> Result<String, String> {
    let events = crate::services::get()
        .map(|s| s.events.clone())
        .ok_or("The services are not running yet.")?;
    Ok(describe_test(&embedding::test_embedder(events).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_supported_provider_and_model_are_saved_in_the_shape_the_engine_reads() {
        let value = embedder_value("cloud", "openai", "text-embedding-3-small").expect("accepted");
        assert_eq!(
            value,
            json!({"provider": "openai", "model": "text-embedding-3-small", "prefer": "cloud"})
        );
    }

    #[test]
    fn only_the_four_cloud_providers_are_accepted() {
        for provider in ["openai", "nebius", "nvidia-nim", "nvidia"] {
            assert!(embedder_value("cloud", provider, "m").is_ok(), "{provider}");
        }
        let refused = embedder_value("cloud", "anthropic", "m").expect_err("not an embedder");
        assert!(
            refused.contains("openai"),
            "the error names what is accepted: {refused}"
        );
    }

    #[test]
    fn a_model_is_needed() {
        assert!(embedder_value("cloud", "openai", "  ").is_err());
    }

    #[test]
    fn preferring_the_local_engine_keeps_the_engine_choice() {
        let value = embedder_value("local", "openai", "m").expect("accepted");
        assert_eq!(value["prefer"], "local");
    }

    #[test]
    fn the_test_result_says_what_the_real_test_measured() {
        let report = json!({
            "model": "openai/text-embedding-3-small",
            "dimensions": 1536,
            "ms": 212,
            "similar": 0.81,
            "unrelated": 0.12,
            "ranksCorrectly": true
        });
        let text = describe_test(&report);
        assert!(text.contains("openai/text-embedding-3-small"), "{text}");
        assert!(text.contains("1536"), "{text}");
        assert!(text.contains("212 ms"), "{text}");
        assert!(text.contains("ranked correctly"), "{text}");
    }

    #[test]
    fn saving_the_engine_keeps_every_other_setting() {
        let mut settings = json!({"autoRetry": false});
        write_engine(
            &mut settings,
            embedder_value("cloud", "nebius", "bge").expect("accepted"),
        );
        assert_eq!(settings["autoRetry"], false);
        assert_eq!(settings["memoryEmbedder"]["model"], "bge");
    }

    #[test]
    fn going_back_to_this_computer_with_nothing_filled_in_removes_the_saved_engine() {
        let mut settings =
            json!({"memoryEmbedder": {"provider": "openai", "model": "m", "prefer": "cloud"}});
        write_engine(
            &mut settings,
            embedder_value("local", "", " ").expect("accepted"),
        );
        assert_eq!(settings, json!({}));
    }
}
