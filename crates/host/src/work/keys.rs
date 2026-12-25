//! The Sarvam key, the same on the person's phone and here through their account. The one typed last, on whichever, is
//! the one they all have. Taking it away here takes it from this computer only.

use serde::{Deserialize, Serialize};
use vivianne_hub_client::{Client, Transport};

use super::folder::sha256;
use super::{parcel, secrets, state};

const FILE: &str = "keys.json";
const SARVAM: &str = "sarvam";

/// What the account and this computer had when they were last compared. Keys are told apart by their hashes.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Put {
    owner: String,
    rev: u64,
    /// The account's key.
    sha256: String,
    /// The key here.
    #[serde(default)]
    here: String,
    /// The key here was typed here, so it stays when the person signs out.
    #[serde(default)]
    typed: bool,
}

/// What to do about a key.
#[derive(Debug, PartialEq, Eq)]
enum Do {
    Nothing,
    /// Gives the account the one from here.
    Send,
    /// Takes the account's, or its absence.
    Take,
}

impl Put {
    /// `here` is the key on this computer now (its hash, empty for none); the account is at `rev` with `there`.
    fn compare(&self, here: &str, rev: u64, there: Option<&str>) -> Do {
        let new_here = !here.is_empty() && here != self.here && here != self.sha256;
        // Each had one before they met: which is newer nobody knows, so neither is thrown away. The next one typed counts.
        let met = !self.sha256.is_empty() || self.rev > 0;
        if new_here && (met || there.is_none()) {
            return Do::Send;
        }
        if rev == self.rev || there == Some(here) || (new_here && !met) {
            return Do::Nothing;
        }
        match there {
            Some(_) => Do::Take,
            // Removed on the phone: a key typed here is this computer's own.
            None if here == self.sha256 && !here.is_empty() && !self.typed => Do::Take,
            None => Do::Nothing,
        }
    }
}

async fn here() -> Option<String> {
    parcel::saved_keys(&[SARVAM.to_owned()])
        .await
        .remove(SARVAM)
}

fn hash(key: Option<&String>) -> String {
    key.map_or_else(String::new, |k| sha256(k.trim().as_bytes()))
}

/// Takes the account's key off this computer again: nobody is signed in, or somebody else. One typed here stays, and is
/// not given to whoever signs in next.
pub(super) async fn leave() -> Result<(), String> {
    let put: Put = state::load(FILE);
    let mut now = hash(here().await.as_ref());
    if !now.is_empty() && now == put.sha256 && !put.typed {
        secrets::keep_key(SARVAM, None).await?;
        now.clear();
    }
    // Nobody was signed in before: what is here is the next person's to share.
    if put.owner.is_empty() {
        return Ok(());
    }
    let left = Put {
        here: now,
        ..Put::default()
    };
    state::save(FILE, &left)
}

/// Compares the account's key with the one here. `true`: this computer's changed.
pub(super) async fn take<T: Transport>(client: &Client<T>) -> Result<bool, String> {
    let owner = client.me().await.map_err(|e| e.to_string())?.user;
    let mut put: Put = state::load(FILE);
    if put.owner != owner {
        leave().await?;
        put = Put {
            owner,
            ..state::load(FILE)
        };
    }
    let before = put.clone();
    let found = client
        .provider_key(SARVAM, put.rev)
        .await
        .map_err(|e| e.to_string())?;
    let key = here().await;
    let mut now = hash(key.as_ref());
    // The service does not repeat the one it was asked with.
    let there = if found.rev == put.rev {
        Some(put.sha256.clone()).filter(|s| !s.is_empty())
    } else {
        found.key.as_ref().map(|k| hash(Some(k)))
    };
    let mut changed = false;
    put.rev = found.rev;
    match before.compare(&now, found.rev, there.as_deref()) {
        Do::Send => {
            let key = key.unwrap_or_default();
            put.rev = client
                .put_provider_key(SARVAM, key.trim())
                .await
                .map_err(|e| e.to_string())?;
            (put.sha256, put.typed) = (now.clone(), true);
        }
        Do::Take => {
            secrets::keep_key(SARVAM, found.key.as_deref()).await?;
            now = there.clone().unwrap_or_default();
            (put.sha256, put.typed) = (now.clone(), false);
            changed = true;
        }
        Do::Nothing => put.sha256 = there.unwrap_or_default(),
    }
    put.here = now;
    if put != before {
        state::save(FILE, &put)?;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(rev: u64, sha256: &str, here: &str, typed: bool) -> Put {
        Put {
            owner: "ada".to_owned(),
            rev,
            sha256: sha256.to_owned(),
            here: here.to_owned(),
            typed,
        }
    }

    #[test]
    fn the_key_typed_last_is_on_every_device() {
        let new = put(0, "", "", false);
        // Only one of them has a key.
        assert_eq!(new.compare("", 1, Some("a")), Do::Take);
        assert_eq!(new.compare("p", 0, None), Do::Send);
        assert_eq!(new.compare("", 0, None), Do::Nothing);
        // They agree, then one of them changes.
        let same = put(3, "a", "a", false);
        assert_eq!(same.compare("a", 3, Some("a")), Do::Nothing);
        assert_eq!(same.compare("b", 3, Some("a")), Do::Send);
        assert_eq!(same.compare("a", 4, Some("c")), Do::Take);
    }

    #[test]
    fn no_key_is_lost_or_handed_to_somebody_else() {
        // Two that never met: both stay, until one is typed.
        let new = put(0, "", "", false);
        assert_eq!(new.compare("p", 2, Some("a")), Do::Nothing);
        let apart = put(2, "a", "p", false);
        assert_eq!(apart.compare("p", 2, Some("a")), Do::Nothing);
        assert_eq!(apart.compare("p", 3, Some("b")), Do::Take);
        assert_eq!(apart.compare("q", 2, Some("a")), Do::Send);
        // Removed on the phone: it goes from here unless it was typed here.
        assert_eq!(put(3, "a", "a", false).compare("a", 4, None), Do::Take);
        assert_eq!(put(3, "a", "a", true).compare("a", 4, None), Do::Nothing);
        // Removed here: neither fetched again nor taken from the others.
        assert_eq!(
            put(3, "a", "a", false).compare("", 3, Some("a")),
            Do::Nothing
        );
        // Left by the person before.
        assert_eq!(put(0, "", "p", false).compare("p", 0, None), Do::Nothing);
    }
}
