//! Settings, Skills: the instruction folders found on this computer, and which of them the agent may load.

use serde::Serialize;
use vivianne_tools::{skill_tool, skills};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillRow {
    pub name: String,
    pub description: String,
    /// Where it came from: `own`, `project`, `claude`, or the plugin's name.
    pub origin: String,
    /// The agent may load it (not switched off, and not marked as for people only).
    pub on: bool,
    /// The model may load it at all; false when the skill is for people only (`disable-model-invocation`).
    pub model_invocable: bool,
}

/// Every skill found, own first, with its switch.
#[must_use]
pub fn list(workspace: Option<&str>) -> Vec<SkillRow> {
    let off = skill_tool::switched_off();
    let root = workspace.map(std::path::Path::new);
    skills::discover(&skills::default_roots(root))
        .into_iter()
        .map(|skill| SkillRow {
            on: skill.model_invocable && !off.contains(&skill.name),
            model_invocable: skill.model_invocable,
            name: skill.name,
            description: skill.description,
            origin: skill.origin,
        })
        .collect()
}

/// # Errors
/// The switch could not be saved.
pub fn set_enabled(name: &str, on: bool) -> Result<(), String> {
    skill_tool::set_enabled(name, on)
}
