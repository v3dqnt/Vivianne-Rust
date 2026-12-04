//! The model picker's rows: the host's list of models, as a searchable list shows it.

use gpui_kit::component::combobox::ComboboxState;
use gpui_kit::component::searchable_list::{SearchableListItem, SearchableVec};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Entity, SharedString, Window, div};
use vivianne_ai::ai::model_discovery::DiscoveredModel;

use crate::theme::{self, color};

pub use vivianne_host::chat::models::AGENT_PROVIDER;
use vivianne_host::chat::models::{self as listed};

/// One model of one provider, as a row of the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChoice {
    choice: listed::ModelChoice,
    /// `provider/id`, what the picker hands back.
    value: String,
}

impl std::ops::Deref for ModelChoice {
    type Target = listed::ModelChoice;

    fn deref(&self) -> &Self::Target {
        &self.choice
    }
}

impl From<listed::ModelChoice> for ModelChoice {
    fn from(choice: listed::ModelChoice) -> Self {
        let value = listed::ModelChoice::value_of(&choice.provider, &choice.id);
        Self { choice, value }
    }
}

impl ModelChoice {
    #[must_use]
    pub fn value_of(provider: &str, id: &str) -> String {
        listed::ModelChoice::value_of(provider, id)
    }
}

impl SearchableListItem for ModelChoice {
    type Value = String;

    fn title(&self) -> SharedString {
        self.name.clone().into()
    }

    fn value(&self) -> &String {
        &self.value
    }

    fn matches(&self, query: &str) -> bool {
        self.choice.matches(query)
    }

    fn render(&self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        row(
            &self.name,
            if self.is_agent() {
                "Coding agent"
            } else {
                &self.provider
            },
        )
    }
}

fn row(name: &str, provider: &str) -> AnyElement {
    div()
        .flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_3()
        .child(div().truncate().child(name.to_owned()))
        .child(
            div()
                .text_xs()
                .text_color(color(theme::palette().ink_muted))
                .child(provider.to_owned()),
        )
        .into_any_element()
}

/// The picker's list state.
pub type Picker = Entity<ComboboxState<SearchableVec<ModelChoice>>>;

/// The rows for what was discovered; see the host's `choices`.
#[must_use]
pub fn choices(models: &[DiscoveredModel], agents: &[(String, String)]) -> Vec<ModelChoice> {
    listed::choices(models, agents).into_iter().map(ModelChoice::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picker_value_is_provider_slash_id() {
        let row = ModelChoice::from(listed::ModelChoice::new("openai", "gpt-5-nano", "Nano"));
        assert_eq!(row.value(), "openai/gpt-5-nano");
        assert_eq!(ModelChoice::value_of("openai", "gpt-5-nano"), "openai/gpt-5-nano");
    }
}
