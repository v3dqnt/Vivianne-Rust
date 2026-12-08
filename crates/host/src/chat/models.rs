//! Every model the saved keys reach, and the coding agents on this computer, as one list to pick from.

use serde::Serialize;
use vivianne_ai::ai::model_discovery::DiscoveredModel;

/// The `provider` of a coding agent in the list (the Agent Client Protocol layer's own name for it).
pub const AGENT_PROVIDER: &str = vivianne_providers::acp::PROVIDER;

/// One model of one provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelChoice {
    pub provider: String,
    pub id: String,
    pub name: String,
    /// Tokens the model can hold at once, when its provider says (many don't).
    pub context_window: Option<u32>,
    /// Whether it can call tools, when its provider's listing says.
    pub tools: Option<bool>,
    /// For a coding agent: the models it offers, from the last time it ran. Empty until it has run once.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub agent_models: Vec<AgentSub>,
}

/// One model a coding agent offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentSub {
    pub id: String,
    pub name: String,
}

impl ModelChoice {
    #[must_use]
    pub fn new(provider: &str, id: &str, name: &str) -> Self {
        Self {
            provider: provider.to_owned(),
            id: id.to_owned(),
            name: name.to_owned(),
            context_window: None,
            tools: None,
            agent_models: Vec::new(),
        }
    }

    /// This coding agent with the models it offers.
    #[must_use]
    pub fn with_agent_models(mut self, models: Vec<AgentSub>) -> Self {
        self.agent_models = models;
        self
    }

    /// A coding agent, shown in the same list as the models.
    #[must_use]
    pub fn agent(id: &str, name: &str) -> Self {
        Self::new(AGENT_PROVIDER, id, name)
    }

    #[must_use]
    pub fn is_agent(&self) -> bool {
        self.provider == AGENT_PROVIDER
    }

    /// `provider/id`, what a picker hands back.
    #[must_use]
    pub fn value_of(provider: &str, id: &str) -> String {
        format!("{provider}/{id}")
    }

    /// Whether a search finds it: by name, id or provider, so "nvidia kimi" and "gpt-5" both find what they should.
    #[must_use]
    pub fn matches(&self, query: &str) -> bool {
        let haystack = format!("{} {} {}", self.provider, self.id, self.name).to_lowercase();
        query
            .to_lowercase()
            .split_whitespace()
            .all(|word| haystack.contains(word))
    }
}

/// Chat models only (no image or audio generators), grouped by provider, A to Z, then the coding agents
/// (id and name each) that can run on this computer.
#[must_use]
pub fn choices(models: &[DiscoveredModel], agents: &[(String, String)]) -> Vec<ModelChoice> {
    let mut out: Vec<ModelChoice> = models
        .iter()
        .filter(|m| !m.is_image_model && !m.is_audio_model)
        .map(|m| ModelChoice {
            context_window: m.context_window,
            tools: m.supports_tools,
            ..ModelChoice::new(&m.provider, &m.id, &m.name)
        })
        .collect();
    out.sort_by(|a, b| {
        (&a.provider, a.name.to_lowercase()).cmp(&(&b.provider, b.name.to_lowercase()))
    });
    out.dedup();
    out.extend(agents.iter().map(|(id, name)| ModelChoice::agent(id, name)));
    out
}

/// Asks every provider with a saved key which models it offers, and which coding agents can run here.
pub async fn discover() -> Vec<ModelChoice> {
    let (discovered, agents) = tokio::join!(
        vivianne_ai::host::discover_models(false),
        vivianne_providers::acp::harnesses()
    );
    // Only agents whose launcher is here can run.
    let agents: Vec<(String, String)> = agents
        .into_iter()
        .filter(|a| a.available)
        .map(|a| (a.id, a.name))
        .collect();
    choices(&discovered, &agents)
        .into_iter()
        .map(|choice| {
            if !choice.is_agent() {
                return choice;
            }
            let offered = vivianne_providers::acp::known_models(&choice.id)
                .into_iter()
                .map(|model| AgentSub {
                    id: model.id,
                    name: model.name,
                })
                .collect();
            choice.with_agent_models(offered)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn discovered(provider: &str, id: &str, image: bool) -> DiscoveredModel {
        DiscoveredModel {
            provider: provider.into(),
            id: id.into(),
            name: id.into(),
            is_image_model: image,
            ..DiscoveredModel::default()
        }
    }

    #[test]
    fn a_choice_carries_whether_its_model_can_call_tools() {
        let mut model = discovered("openrouter", "some/model", false);
        model.supports_tools = Some(false);
        assert_eq!(choices(&[model], &[])[0].tools, Some(false));
        assert_eq!(
            choices(&[discovered("openai", "gpt-5", false)], &[])[0].tools,
            None
        );
    }

    #[test]
    fn image_models_are_left_out_and_the_rest_sorted_by_provider() {
        let found = [
            discovered("openai", "gpt-5", false),
            discovered("google", "imagen", true),
            discovered("google", "gemini", false),
        ];
        let names: Vec<_> = choices(&found, &[])
            .iter()
            .map(|c| ModelChoice::value_of(&c.provider, &c.id))
            .collect();
        assert_eq!(names, ["google/gemini", "openai/gpt-5"]);
    }

    #[test]
    fn coding_agents_follow_the_models_and_are_told_apart() {
        let found = [discovered("openai", "gpt-5", false)];
        let list = choices(
            &found,
            &[("claude-acp".to_owned(), "Claude Code".to_owned())],
        );
        assert_eq!(list.len(), 2);
        assert!(list[1].is_agent() && !list[0].is_agent());
        assert_eq!(
            ModelChoice::value_of(&list[1].provider, &list[1].id),
            "harness/claude-acp"
        );
    }

    #[test]
    fn search_finds_a_model_by_any_part_of_its_name() {
        let model = ModelChoice::new("nvidia", "moonshotai/kimi-k2.6", "Kimi K2.6");
        assert!(model.matches("kimi"));
        assert!(model.matches("nvidia kimi"));
        assert!(model.matches("MOONSHOT"));
        assert!(!model.matches("gpt"));
    }
}
