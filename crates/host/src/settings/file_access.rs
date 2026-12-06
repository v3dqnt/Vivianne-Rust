//! The file access mode new conversations start in (`sandbox` in `settings.json`). Open conversations keep theirs.

use serde::Serialize;
use serde_json::Value;
use vivianne_tools::confinement::{self, SandboxMode};

use crate::chat::controller::needs_risk_ok;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeChoice {
    pub id: String,
    pub label: String,
    pub hint: String,
    /// Picking it from the current one should be asked about first.
    pub needs_ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileAccess {
    pub current: String,
    /// `VIV_SANDBOX` is set, so it is what new conversations get.
    pub overridden: bool,
    pub modes: Vec<ModeChoice>,
}

#[must_use]
pub fn read_in(settings: &Value, overridden: bool) -> FileAccess {
    let current = confinement::mode_from_setting(settings["sandbox"].as_str()).0;
    FileAccess {
        current: current.as_str().to_owned(),
        overridden,
        modes: SandboxMode::ALL
            .into_iter()
            .map(|mode| ModeChoice {
                id: mode.as_str().to_owned(),
                label: confinement::label(mode).to_owned(),
                hint: confinement::hint(mode).to_owned(),
                needs_ok: needs_risk_ok(current, mode),
            })
            .collect(),
    }
}

#[must_use]
pub fn read() -> FileAccess {
    read_in(&super::stored(), std::env::var_os("VIV_SANDBOX").is_some())
}

/// Makes `mode` what new conversations start in. The interface asks first where a mode says it should.
///
/// # Errors
/// No mode with that name, or a failed write.
pub async fn set_default(mode: &str) -> Result<(), String> {
    let mode = SandboxMode::ALL
        .into_iter()
        .find(|known| known.as_str() == mode)
        .ok_or_else(|| format!("no such file access mode: {mode}"))?;
    super::save(move |s| s["sandbox"] = mode.as_str().into()).await
}
