//! Where models come from. No key is part of anything read from here: a key only goes in.

pub mod agents;
pub mod custom;
pub mod keys;
pub mod media;
pub mod routing;

use std::collections::HashMap;

use serde::Serialize;
use vivianne_ai::ai::provider_registry::{Needs, PROVIDERS};
use vivianne_ai::custom_providers::CustomProvider;
use vivianne_ai::providers::{Hub, KeySource};

/// The gateway is routed outside the registry, and takes one key like the rest.
const VERCEL: (&str, &str) = ("vercel", "Vercel AI Gateway");

/// The providers that take one API key, as (id, name), from the engine's own registry.
pub fn key_providers() -> impl Iterator<Item = (&'static str, &'static str)> {
    PROVIDERS
        .iter()
        .filter(|known| known.needs == Needs::Key)
        .map(|known| (known.id, known.name))
        .chain(std::iter::once(VERCEL))
}

/// The name shown for a provider id.
#[must_use]
pub fn provider_name(id: &str) -> String {
    PROVIDERS
        .iter()
        .map(|known| (known.id, known.name))
        .chain(std::iter::once(VERCEL))
        .find(|(p, _)| *p == id)
        .map_or_else(|| id.to_owned(), |(_, name)| name.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cloud {
    pub id: String,
    pub name: String,
    /// There is a key, saved here or in the environment.
    pub connected: bool,
    /// The key is saved here, so it can be removed.
    pub saved: bool,
    pub source_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Providers {
    pub cloud: Vec<Cloud>,
    pub custom: Vec<custom::Custom>,
}

fn cloud(id: &str, name: &str, source: Option<KeySource>) -> Cloud {
    Cloud {
        id: id.to_owned(),
        name: name.to_owned(),
        connected: keys::connected(source),
        saved: source == Some(KeySource::Saved),
        source_label: keys::source_label(source).to_owned(),
    }
}

/// The page from what settings and the key store said.
#[must_use]
pub fn page_of(custom: &[CustomProvider], sources: &HashMap<String, KeySource>) -> Providers {
    Providers {
        cloud: key_providers()
            .map(|(id, name)| cloud(id, name, sources.get(id).copied()))
            .collect(),
        custom: custom
            .iter()
            .map(|p| custom::view(p, keys::connected(sources.get(&p.id).copied())))
            .collect(),
    }
}

/// Reads the custom providers and asks the key store who has a key.
pub async fn page(hub: &Hub) -> Providers {
    let custom = vivianne_ai::custom_providers::list().await;
    let mut ids: Vec<String> = key_providers().map(|(id, _)| id.to_owned()).collect();
    ids.extend(custom.iter().map(|p| p.id.clone()));
    page_of(&custom, &hub.sources(&ids).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_provider_with_one_key_is_offered_and_can_hold_it() {
        let offered: Vec<_> = page_of(&[], &HashMap::new()).cloud;
        for known in PROVIDERS {
            let listed = offered.iter().any(|c| c.id == known.id);
            assert_eq!(listed, known.needs == Needs::Key, "{}", known.id);
        }
        for provider in &offered {
            assert!(keys::known(&provider.id).is_ok(), "{}", provider.id);
        }
    }

    #[test]
    fn a_provider_is_connected_by_a_saved_or_environment_key_only() {
        let sources = HashMap::from([
            ("anthropic".to_owned(), KeySource::Saved),
            ("openai".to_owned(), KeySource::Environment),
            ("google".to_owned(), KeySource::None),
        ]);
        let page = page_of(&[], &sources);
        let of = |id: &str| {
            page.cloud
                .iter()
                .find(|c| c.id == id)
                .expect("listed")
                .clone()
        };
        assert!(of("anthropic").connected && of("anthropic").saved);
        assert!(of("openai").connected && !of("openai").saved);
        assert!(!of("google").connected && !of("groq").connected);
        assert_eq!(of("openai").source_label, "From an environment variable");
    }
}
