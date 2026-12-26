//! What the Settings pages show and change, a module per page. A change writes only its own keys, and says why when
//! it was not saved.

pub mod advisors;
pub mod automations;
pub mod connections;
pub mod devices;
pub mod diagnostics;
pub mod failure_rules;
pub mod file_access;
pub mod layout;
pub mod machines;
pub mod memory;
pub mod operate;
pub mod providers;
pub mod reliability;
pub mod schedules;
pub mod skills;
pub mod source_control;
pub mod tasks;
pub mod updates;

use serde_json::Value;

/// What `settings.json` holds now.
#[must_use]
pub fn stored() -> Value {
    vivianne_ai::host::settings_blocking()
}

/// Makes one change to `settings.json`.
///
/// # Errors
/// When it could not be written.
pub async fn save(change: impl FnOnce(&mut Value) + Send + 'static) -> Result<(), String> {
    vivianne_ai::host::update_settings(change).await
}
