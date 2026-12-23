//! Settings, Skills: the instruction folders found on this computer, and which of them the agent may load.

use serde::Serialize;
use vivianne_tools::skills::Skill;
use vivianne_tools::{skill_index, skill_search, skill_tool};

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
    /// The group it is shown under: the author's `category:`, else the best fit from its words.
    pub category: String,
}

/// The most rows a search returns.
const FOUND: usize = 100;

fn row(skill: Skill, off: &std::collections::BTreeSet<String>) -> SkillRow {
    SkillRow {
        on: skill.model_invocable && !off.contains(&skill.name),
        model_invocable: skill.model_invocable,
        category: skill_search::category_of(&skill),
        name: skill.name,
        description: skill.description,
        origin: skill.origin,
    }
}

/// Every skill found, own first, with its switch.
#[must_use]
pub fn list(workspace: Option<&str>) -> Vec<SkillRow> {
    let off = skill_tool::switched_off();
    skill_index::list(workspace.map(std::path::Path::new))
        .into_iter()
        .map(|skill| row(skill, &off))
        .collect()
}

/// The skills that fit `query`, best first, ranked the way the agent's own search ranks them.
#[must_use]
pub fn search(workspace: Option<&str>, query: &str) -> Vec<SkillRow> {
    let off = skill_tool::switched_off();
    skill_index::search(workspace.map(std::path::Path::new), query, FOUND)
        .into_iter()
        .map(|(skill, _)| row(skill, &off))
        .collect()
}

/// # Errors
/// The switch could not be saved.
pub fn set_enabled(name: &str, on: bool) -> Result<(), String> {
    skill_tool::set_enabled(name, on)
}
