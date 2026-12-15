//! The media services' keys (fal.ai, Higgsfield). They make pictures, video and sound for the `generate_media` tool,
//! not chat replies, so they are kept apart from the chat providers: never in the composer's model list, routing, or
//! the count of connected providers. Keys go into the keychain and never come back out.

use serde::Serialize;
use vivianne_ai::ai::media::{self, Kind, Pick, Service};
use vivianne_ai::providers::Hub;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaService {
    pub id: &'static str,
    pub name: &'static str,
    /// What it makes, in a few words.
    pub makes: &'static str,
    /// What its key looks like.
    pub key_hint: &'static str,
    /// A key is saved in the keychain.
    pub saved: bool,
    /// A key comes from the environment instead.
    pub from_env: bool,
}

fn about(service: Service) -> (&'static str, &'static str) {
    match service {
        Service::Fal => (
            "Images, video and speech from hundreds of models",
            "The key from fal.ai/dashboard/keys",
        ),
        Service::Higgsfield => ("Images and video", "Key ID and secret, written id:secret"),
    }
}

#[must_use]
pub fn list() -> Vec<MediaService> {
    Service::ALL
        .into_iter()
        .map(|service| {
            let saved = vivianne_ai::host::stored_api_key(service.id()).is_some();
            let (makes, key_hint) = about(service);
            MediaService {
                id: service.id(),
                name: service.name(),
                makes,
                key_hint,
                saved,
                from_env: !saved && media::key(service).is_some(),
            }
        })
        .collect()
}

fn service(id: &str) -> Result<Service, String> {
    Service::parse(id).ok_or_else(|| format!("There is no media service called {id}."))
}

/// # Errors
/// An unknown service, a Higgsfield key without its secret, or a key store that refused.
pub async fn save(hub: &Hub, id: &str, key: &str) -> Result<(), String> {
    let service = service(id)?;
    let key = key.trim();
    if service == Service::Higgsfield
        && !key
            .split_once(':')
            .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())
    {
        return Err("Higgsfield needs the key ID and its secret, written id:secret.".to_owned());
    }
    hub.save_key(service.id(), key).await
}

/// # Errors
/// An unknown service, or a key store that refused.
pub async fn delete(hub: &Hub, id: &str) -> Result<(), String> {
    hub.delete_key(service(id)?.id()).await
}

/// The model picked for each kind; a kind left out is off.
#[derive(Debug, Clone, Serialize)]
pub struct Picks {
    pub image: Option<Pick>,
    pub video: Option<Pick>,
    pub audio: Option<Pick>,
}

#[must_use]
pub fn picks() -> Picks {
    Picks {
        image: media::pick(Kind::Image),
        video: media::pick(Kind::Video),
        audio: media::pick(Kind::Audio),
    }
}

/// Picks `model` on `service` for `kind`; an empty model turns the kind off.
///
/// # Errors
/// An unknown kind or service, a bad model id, or settings that could not be written.
pub async fn set_pick(kind: &str, service: &str, model: &str) -> Result<(), String> {
    let kind = Kind::parse(kind).ok_or_else(|| format!("{kind} is not image, video or audio."))?;
    let model = model.trim();
    let pick = (!model.is_empty()).then(|| Pick {
        service: service.to_owned(),
        model: model.to_owned(),
    });
    media::set_pick(kind, pick).await
}
