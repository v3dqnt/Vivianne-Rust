//! The cloud search engine's fields on the Memory page. What they write and read is in the host.

use serde_json::Value;
use vivianne_ui_base::settings::memory::engine::engine_in;

use crate::values::Values;

/// Fills the page's fields from the saved settings.
pub fn load_engine(settings: &Value, v: &mut Values) {
    let engine = engine_in(settings);
    v.cloud_prefer = engine.prefer;
    v.cloud_provider = engine.provider;
    v.cloud_model = engine.model;
}

#[cfg(test)]
#[path = "memory_embedder_tests.rs"]
mod tests;
