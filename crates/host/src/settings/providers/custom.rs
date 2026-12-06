//! Providers the person defines: a server speaking one of four wire formats, its address, a key and its models.

use serde::{Deserialize, Serialize};
use vivianne_ai::custom_providers::{self, ApiFormat, CustomModel, CustomProvider};
use vivianne_ai::providers::Hub;

/// The context window a model gets when none is typed.
pub const DEFAULT_CONTEXT: u64 = 200_000;
const NEEDS_NAME_AND_URL: &str = "A provider needs a name and a base URL.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub id: String,
    pub context_window: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Custom {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub format: String,
    pub format_label: String,
    pub models: Vec<Model>,
    /// There is a key for it.
    pub connected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Format {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormModel {
    pub id: String,
    #[serde(default)]
    pub context_window: Option<u64>,
}

/// What the provider form holds. No `Debug`: it carries a key.
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Form {
    /// The provider being edited; none for a new one.
    pub id: Option<String>,
    pub name: String,
    pub base_url: String,
    /// Only read for a new provider.
    pub format: Option<String>,
    /// Blank keeps the key there is.
    pub key: String,
    /// Only read for a new provider.
    pub models: Vec<FormModel>,
}

impl std::fmt::Debug for Form {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Form")
            .field("id", &self.id)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[must_use]
pub fn view(provider: &CustomProvider, connected: bool) -> Custom {
    Custom {
        id: provider.id.clone(),
        name: provider.name.clone(),
        base_url: provider.base_url.clone(),
        format: provider.api_format.name().to_owned(),
        format_label: provider.api_format.label().to_owned(),
        models: provider
            .models
            .iter()
            .map(|m| Model {
                id: m.id.clone(),
                context_window: m.context_window,
            })
            .collect(),
        connected,
    }
}

#[must_use]
pub fn formats() -> Vec<Format> {
    ApiFormat::ALL
        .into_iter()
        .map(|f| Format {
            id: f.name().to_owned(),
            label: f.label().to_owned(),
        })
        .collect()
}

/// The providers in settings, without asking whether they have keys.
pub async fn list() -> Vec<Custom> {
    custom_providers::list()
        .await
        .iter()
        .map(|p| view(p, false))
        .collect()
}

/// A model as typed. A blank id is no model; a missing or zero context window is the default.
#[must_use]
pub fn model_of(id: &str, context: Option<u64>) -> Option<CustomModel> {
    let id = id.trim();
    (!id.is_empty()).then(|| CustomModel {
        id: id.to_owned(),
        context_window: context.filter(|n| *n > 0).unwrap_or(DEFAULT_CONTEXT),
        max_output_tokens: None,
    })
}

/// Adds the model, or replaces the one with its id.
pub fn put_model(provider: &mut CustomProvider, model: CustomModel) {
    provider.models.retain(|m| m.id != model.id);
    provider.models.push(model);
}

/// The provider the form describes. An edit changes the name and address; the format and models stay.
///
/// # Errors
/// A missing name or address, an unknown format, or an edit of a provider that is gone.
pub fn build(form: &Form, saved: &[CustomProvider]) -> Result<CustomProvider, String> {
    let (name, url) = (form.name.trim(), form.base_url.trim());
    if name.is_empty() || url.is_empty() {
        return Err(NEEDS_NAME_AND_URL.to_owned());
    }
    if let Some(id) = &form.id {
        let mut provider = saved
            .iter()
            .find(|p| p.id == *id)
            .cloned()
            .ok_or("That provider is no longer there.")?;
        name.clone_into(&mut provider.name);
        url.clone_into(&mut provider.base_url);
        return Ok(provider);
    }
    let format = match &form.format {
        None => ApiFormat::OpenAiChat,
        Some(word) => ApiFormat::ALL
            .into_iter()
            .find(|f| f.name() == word)
            .ok_or_else(|| format!("There is no wire format called {word}."))?,
    };
    let mut provider = CustomProvider {
        id: custom_providers::new_id(format),
        name: name.to_owned(),
        base_url: url.to_owned(),
        api_format: format,
        models: Vec::new(),
    };
    for model in form
        .models
        .iter()
        .filter_map(|m| model_of(&m.id, m.context_window))
    {
        put_model(&mut provider, model);
    }
    Ok(provider)
}

/// Saves the form, its key first, and gives the provider's id.
///
/// # Errors
/// A form that describes no provider, a key with nowhere to keep it, or a failed write.
pub async fn save(hub: Option<&Hub>, form: Form) -> Result<String, String> {
    let provider = build(&form, &custom_providers::list().await)?;
    if !form.key.trim().is_empty() {
        hub.ok_or("The key store could not be opened.")?
            .save_key(&provider.id, &form.key)
            .await?;
    }
    let id = provider.id.clone();
    custom_providers::save(provider).await?;
    Ok(id)
}

async fn change(id: &str, edit: impl FnOnce(&mut CustomProvider)) -> Result<(), String> {
    let mut provider = custom_providers::list()
        .await
        .into_iter()
        .find(|p| p.id == id)
        .ok_or("That provider is no longer there.")?;
    edit(&mut provider);
    custom_providers::save(provider).await
}

/// # Errors
/// A blank model id, a provider that is gone, or a failed write.
pub async fn add_model(id: &str, model: &str, context: Option<u64>) -> Result<(), String> {
    let model = model_of(model, context).ok_or("Type the model's id.")?;
    change(id, move |p| put_model(p, model)).await
}

/// # Errors
/// A provider that is gone, or a failed write.
pub async fn remove_model(id: &str, model: &str) -> Result<(), String> {
    change(id, |p| p.models.retain(|m| m.id != model)).await
}

/// Takes the provider and its key away.
///
/// # Errors
/// A failed write.
pub async fn remove(hub: &Hub, id: &str) -> Result<(), String> {
    // A provider with no key saved has nothing to delete there.
    let _ = hub.delete_key(id).await;
    custom_providers::remove(id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(name: &str, url: &str) -> Form {
        Form {
            name: name.into(),
            base_url: url.into(),
            ..Form::default()
        }
    }

    #[test]
    fn a_new_provider_needs_a_name_and_address_and_drops_blank_models() {
        assert_eq!(
            build(&form(" ", "https://x"), &[]),
            Err(NEEDS_NAME_AND_URL.to_owned())
        );
        let mut typed = form(" Acme ", "https://x/v1 ");
        typed.models = vec![
            FormModel {
                id: " m ".into(),
                context_window: Some(0),
            },
            FormModel {
                id: " ".into(),
                context_window: None,
            },
            FormModel {
                id: "m".into(),
                context_window: Some(1000),
            },
        ];
        let provider = build(&typed, &[]).expect("a provider");
        assert_eq!(
            (provider.name.as_str(), provider.base_url.as_str()),
            ("Acme", "https://x/v1")
        );
        assert_eq!(provider.api_format, ApiFormat::OpenAiChat);
        assert_eq!(provider.models.len(), 1);
        assert_eq!(provider.models[0].context_window, 1000);
        assert_eq!(
            model_of("m", None).expect("a model").context_window,
            DEFAULT_CONTEXT
        );
    }

    #[test]
    fn an_edit_keeps_the_format_and_models() {
        let mut first = form("Acme", "https://x");
        first.format = Some("anthropicMessages".into());
        first.models = vec![FormModel {
            id: "m".into(),
            context_window: None,
        }];
        let saved = build(&first, &[]).expect("a provider");
        let mut edit = form("Acme 2", "https://y");
        edit.id = Some(saved.id.clone());
        edit.format = Some("openAiChat".into());
        let changed = build(&edit, std::slice::from_ref(&saved)).expect("the edit");
        assert_eq!(changed.api_format, ApiFormat::AnthropicMessages);
        assert_eq!(changed.models, saved.models);
        assert_eq!(changed.name, "Acme 2");
        assert!(build(&edit, &[]).is_err());
    }
}
