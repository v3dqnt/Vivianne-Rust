//! The Hindsight connection the app keeps for every project.

use serde::{Deserialize, Serialize};
use vivianne_memory::hindsight::{self, Config, Shown};

/// The connection as saved. The key is never part of it: `has_key` says only whether one is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HindsightSettings {
    pub enabled: bool,
    pub url: String,
    pub bank: String,
    pub retain: bool,
    pub has_key: bool,
}

fn config(settings: &HindsightSettings) -> Config {
    Config {
        enabled: settings.enabled,
        url: settings.url.clone(),
        bank: settings.bank.clone(),
        retain: settings.retain,
    }
}

fn view(shown: Shown) -> HindsightSettings {
    HindsightSettings {
        enabled: shown.config.enabled,
        url: shown.config.url,
        bank: shown.config.bank,
        retain: shown.config.retain,
        has_key: shown.has_key,
    }
}

/// The key to send with a save, from the box's text. The box is never filled from the store, so an empty one keeps
/// the stored key.
#[must_use]
pub fn key_change(typed: &str) -> Option<String> {
    let key = typed.trim();
    (!key.is_empty()).then(|| key.to_owned())
}

/// # Errors
/// When what is saved could not be read.
pub async fn read() -> Result<HindsightSettings, String> {
    Ok(view(hindsight::cmd_hindsight_get().await?))
}

/// `key`: `None` keeps the stored key.
///
/// # Errors
/// A connection the store refuses, or a failed write.
pub async fn save(
    settings: HindsightSettings,
    key: Option<String>,
) -> Result<HindsightSettings, String> {
    Ok(view(
        hindsight::cmd_hindsight_set(config(&settings), key).await?,
    ))
}

/// # Errors
/// Why the server could not be used.
pub async fn test(settings: HindsightSettings) -> Result<String, String> {
    hindsight::cmd_hindsight_test(config(&settings)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_box_keeps_the_stored_key() {
        assert_eq!(key_change("  "), None);
        assert_eq!(key_change(" k "), Some("k".to_owned()));
    }
}
