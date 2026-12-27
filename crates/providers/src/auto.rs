//! The model to use when nobody has picked one: one a saved key reaches, chosen from what the providers themselves
//! listed. Nothing is judged from a model's name.

use std::cmp::Reverse;
use std::sync::Mutex;

use vivianne_ai::ai::model_discovery::DiscoveredModel;
use vivianne_ai::ai::provider_registry::{Needs, PROVIDERS};

use crate::env::{Selection, is_usable};

/// The last automatic choice, so that a refreshed list does not move later threads to another model. It is not saved:
/// it is not the person's pick.
static HELD: Mutex<Option<Selection>> = Mutex::new(None);

/// Whether there is a key for anything, the models of which may not have been listed yet.
#[must_use]
pub fn any_key() -> bool {
    PROVIDERS
        .iter()
        .filter(|known| matches!(known.needs, Needs::Key | Needs::SignIn))
        .map(|known| known.id)
        .chain(["vercel"])
        .any(is_usable)
}

/// Listings without capability data mix in models that do not converse at all.
fn talks(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    [
        "embed",
        "moderation",
        "rerank",
        "guard",
        "realtime",
        "transcribe",
    ]
    .iter()
    .all(|kind| !id.contains(kind))
}

/// The one to hold on to: `held` while its key is there, else the best of `models`. A model that can call tools comes
/// first, then the longest context, then the order the providers gave.
#[must_use]
pub fn choose(
    held: Option<Selection>,
    models: &[DiscoveredModel],
    wanted: Option<&str>,
    usable: impl Fn(&str) -> bool,
) -> Option<Selection> {
    let fits = |provider: &str| wanted.is_none_or(|w| w == provider) && usable(provider);
    held.filter(|s| fits(&s.provider)).or_else(|| {
        models
            .iter()
            .filter(|m| !m.is_image_model && !m.is_audio_model && m.supports_tools != Some(false))
            .filter(|m| fits(&m.provider) && talks(&m.id))
            .min_by_key(|m| (m.supports_tools != Some(true), Reverse(m.context_window)))
            .map(|m| Selection {
                provider: m.provider.clone(),
                model: m.id.clone(),
            })
    })
}

/// [`choose`] over the last list of models fetched.
pub(crate) fn automatic(wanted: Option<&str>) -> Option<Selection> {
    let mut held = HELD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let models = vivianne_ai::ai::model_discovery::known_models();
    let chosen = choose(held.clone(), &models, wanted, is_usable);
    held.clone_from(&chosen);
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(
        provider: &str,
        id: &str,
        tools: Option<bool>,
        window: Option<u32>,
    ) -> DiscoveredModel {
        DiscoveredModel {
            provider: provider.into(),
            id: id.into(),
            supports_tools: tools,
            context_window: window,
            ..DiscoveredModel::default()
        }
    }

    fn id(chosen: Option<Selection>) -> Option<String> {
        chosen.map(|s| s.model)
    }

    #[test]
    fn any_listed_model_with_a_key_can_be_the_one() {
        let models = [
            model("a", "no-tools", Some(false), Some(900)),
            model("a", "unsaid", None, Some(900)),
            model("b", "small", Some(true), Some(1)),
            model("b", "large", Some(true), Some(2)),
        ];
        assert_eq!(
            id(choose(None, &models, None, |_| true)),
            Some("large".into())
        );
        assert_eq!(
            id(choose(None, &models, None, |p| p == "a")),
            Some("unsaid".into())
        );
    }

    #[test]
    fn models_that_do_not_converse_are_passed_over() {
        let models = [
            model("a", "text-embedding-3", None, None),
            model("a", "omni-moderation", None, None),
            model("a", "chat", None, None),
        ];
        assert_eq!(
            id(choose(None, &models, None, |_| true)),
            Some("chat".into())
        );
    }

    #[test]
    fn no_key_is_no_model_and_a_key_that_arrives_is_used() {
        let models = [model("a", "one", None, None)];
        assert_eq!(choose(None, &models, None, |_| false), None);
        assert_eq!(
            id(choose(None, &models, None, |_| true)),
            Some("one".into())
        );
    }

    #[test]
    fn a_choice_stays_until_its_key_goes() {
        let held = Some(Selection {
            provider: "a".into(),
            model: "first".into(),
        });
        let better = [model("b", "better", Some(true), Some(9))];
        assert_eq!(
            id(choose(held.clone(), &better, None, |_| true)),
            Some("first".into())
        );
        assert_eq!(
            id(choose(held, &better, None, |p| p == "b")),
            Some("better".into())
        );
    }
}
