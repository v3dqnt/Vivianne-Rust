//! The Sarvam key the person typed on their phone, brought here through their account. One typed on this computer is
//! left alone.

use serde::{Deserialize, Serialize};
use vivianne_hub_client::{Client, Transport};

use super::folder::sha256;
use super::{parcel, secrets, state};

const FILE: &str = "keys.json";
const SARVAM: &str = "sarvam";

/// The account's key as it was last put here: whose, its revision, and what tells it from one typed here.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Put {
    owner: String,
    rev: u64,
    sha256: String,
}

impl Put {
    /// The key here now, and whether it may be replaced: there is none, or it is the one put here.
    async fn here(&self) -> (Option<String>, bool) {
        let here = parcel::saved_keys(&[SARVAM.to_owned()])
            .await
            .remove(SARVAM);
        let ours = here
            .as_ref()
            .is_none_or(|key| sha256(key.as_bytes()) == self.sha256);
        (here, ours)
    }
}

/// Takes the account's key off this computer again: nobody is signed in, or somebody else.
pub(super) async fn leave() -> Result<(), String> {
    let put: Put = state::load(FILE);
    if let (Some(_), true) = put.here().await {
        secrets::keep_key(SARVAM, None).await?;
    }
    state::save(FILE, &Put::default())
}

/// Looks whether the account has another key than the last time. `true`: this computer's changed.
pub(super) async fn take<T: Transport>(client: &Client<T>) -> Result<bool, String> {
    let owner = client.me().await.map_err(|e| e.to_string())?.user;
    let mut put: Put = state::load(FILE);
    if put.owner != owner {
        leave().await?;
        put = Put {
            owner,
            ..Put::default()
        };
    }
    let found = client
        .provider_key(SARVAM, put.rev)
        .await
        .map_err(|e| e.to_string())?;
    if found.rev == put.rev {
        return state::save(FILE, &put).map(|()| false);
    }
    let (here, ours) = put.here().await;
    let change = ours && here != found.key;
    if change {
        secrets::keep_key(SARVAM, found.key.as_deref()).await?;
    }
    put.rev = found.rev;
    put.sha256 = found.key.map_or_else(String::new, |k| sha256(k.as_bytes()));
    state::save(FILE, &put)?;
    Ok(change)
}
