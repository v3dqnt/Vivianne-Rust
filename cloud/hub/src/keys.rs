//! A provider key the person typed on one device, for their other devices: `/v1/keys/{name}`. It is sealed with a key
//! only this service has (`HUB_KEYS_SECRET`), so a copy of the database gives none away. Whoever runs the service can
//! open them, and the apps say so. Without that secret nothing is kept.

use std::sync::Arc;

use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, Salt};
use serde::Deserialize;
use serde_json::json;
use vivianne_projects::model::UserId;

use crate::answer::Incoming;
use crate::api::{Response, failure, refused};
use crate::backend::Backend;
use crate::jobs::{Cell, Cells, Row, cells, one};
use crate::page_answer::blocking;
use crate::signin::SignIns;

/// The ones there are devices for.
const NAMES: [&str; 1] = ["sarvam"];
const MOST_KEY: usize = 512;
/// How the rest is sealed, so that it can be done another way later.
const VERSION: u8 = 1;

/// Seals and opens keys.
pub struct Vault(LessSafeKey);

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Vault")
    }
}

/// What a sealed key belongs to: moved to another person's row, or under another name, it does not open.
fn belongs(member: &str, name: &str) -> Aad<Vec<u8>> {
    Aad::from(format!("viv-key\n{member}\n{name}").into_bytes())
}

impl Vault {
    /// # Errors
    /// The secret is too short to be one.
    pub fn new(secret: &str) -> Result<Self, String> {
        let secret = secret.trim();
        if secret.len() < 32 {
            return Err("HUB_KEYS_SECRET is at least 32 random characters".to_owned());
        }
        let wrong = |_| "HUB_KEYS_SECRET could not be used".to_owned();
        let made = Salt::new(HKDF_SHA256, b"viv-hub").extract(secret.as_bytes());
        let key: UnboundKey = made
            .expand(&[b"provider keys"], &AES_256_GCM)
            .map_err(wrong)?
            .into();
        Ok(Self(LessSafeKey::new(key)))
    }

    fn seal(&self, member: &str, name: &str, key: &str) -> Option<Vec<u8>> {
        let mut nonce = [0; NONCE_LEN];
        rand::TryRngCore::try_fill_bytes(&mut rand::rngs::OsRng, &mut nonce).ok()?;
        let mut sealed = key.as_bytes().to_vec();
        self.0
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                belongs(member, name),
                &mut sealed,
            )
            .ok()?;
        Some([&[VERSION][..], &nonce, &sealed].concat())
    }

    fn open(&self, member: &str, name: &str, body: &[u8]) -> Option<String> {
        let (version, rest) = body.split_first()?;
        let (nonce, sealed) = rest.split_at_checked(NONCE_LEN)?;
        if *version != VERSION {
            return None;
        }
        let mut sealed = sealed.to_vec();
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let open = self
            .0
            .open_in_place(nonce, belongs(member, name), &mut sealed)
            .ok()?;
        String::from_utf8(open.to_vec()).ok()
    }
}

/// What is kept under a name: its revision, and the key unless it was removed.
pub(crate) fn kept(
    db: &impl Cells,
    vault: &Vault,
    member: &UserId,
    name: &str,
) -> Result<(u64, Option<String>), Response> {
    let found = one(
        db,
        "SELECT rev, deleted, body FROM hub_account_keys WHERE member = $1 AND name = $2",
        cells![member.0.as_str(), name],
        |r| Ok((r.int()?, r.int()? != 0, r.bytes()?)),
    )
    .map_err(|e| refused(&e.into()))?;
    match found {
        None => Ok((0, None)),
        Some((rev, true, _)) => Ok((rev, None)),
        Some((rev, false, body)) => match vault.open(&member.0, name, &body) {
            Some(key) => Ok((rev, Some(key))),
            None => Err(failure(503, "the key could not be opened; type it again")),
        },
    }
}

/// The last one written counts. Removing leaves an empty row, so that the other devices hear of it.
fn write(
    db: &impl Cells,
    member: &UserId,
    now: u64,
    name: &str,
    sealed: Option<&[u8]>,
) -> Result<u64, Response> {
    let wrong = |e: vivianne_projects::store::StoreError| refused(&e.into());
    let (me, deleted) = (member.0.as_str(), u64::from(sealed.is_none()));
    db.change(
        "INSERT INTO hub_account_keys (member, name, rev, updated_at, deleted, body) VALUES ($1, $2, 1, $3, $4, $5) \
         ON CONFLICT (member, name) DO UPDATE SET rev = hub_account_keys.rev + 1, updated_at = excluded.updated_at, \
         deleted = excluded.deleted, body = excluded.body",
        cells![me, name, now, deleted, sealed.unwrap_or_default()],
    )
    .map_err(wrong)?;
    // What was wrong with the last cloud machine may have been the key.
    let sql = "UPDATE hub_machines SET why = '' WHERE member = $1 AND state = 'off'";
    db.change(sql, cells![me]).map_err(wrong)?;
    let sql = "SELECT rev FROM hub_account_keys WHERE member = $1 AND name = $2";
    Ok(one(db, sql, cells![me, name], Row::int)
        .map_err(wrong)?
        .unwrap_or(0))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct New {
    key: String,
}

pub(crate) async fn answer<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: &Incoming,
) -> Option<Response> {
    let name = request.path.strip_prefix("/v1/keys/")?;
    let name = NAMES.into_iter().find(|n| *n == name)?;
    let method = request.method.clone();
    let (vault, sent) = (sign_ins.vault(), request.body.clone());
    let have: u64 = request
        .query
        .strip_prefix("have=")
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let done = blocking(db, now, request, move |projects, call| {
        let vault = vault.ok_or_else(|| failure(503, "this service does not keep keys yet"))?;
        let (db, me) = (projects.store, &call.user);
        let body = match method.as_str() {
            "GET" => {
                let (rev, key) = kept(db, &vault, me, name)?;
                // The device has this one: it is not sent again.
                if rev == have {
                    json!({ "rev": rev })
                } else {
                    json!({ "rev": rev, "key": key })
                }
            }
            "PUT" => {
                let new: New = serde_json::from_slice(&sent)
                    .map_err(|_| failure(400, "the request body is not what this call takes"))?;
                let key = new.key.trim();
                if key.len() < 8
                    || key.len() > MOST_KEY
                    || !key.bytes().all(|b| b.is_ascii_graphic())
                {
                    return Err(failure(400, "that is not a key"));
                }
                let sealed = vault
                    .seal(&me.0, name, key)
                    .ok_or_else(|| failure(503, "the key could not be sealed"))?;
                json!({ "rev": write(db, me, now, name, Some(&sealed))? })
            }
            "DELETE" => json!({ "rev": write(db, me, now, name, None)? }),
            _ => return Err(failure(405, "that is not a call for a key")),
        };
        Ok(Response { status: 200, body })
    });
    Some(done.await.unwrap_or_else(|refusal| refusal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_key_opens_only_in_its_own_row_and_whole() {
        assert!(Vault::new("short").is_err());
        let vault = Vault::new(&"s".repeat(32)).unwrap();
        let body = vault.seal("ada", "sarvam", "sk_abc_123").unwrap();
        assert!(!body.windows(6).any(|w| w == b"sk_abc"));
        assert_ne!(body, vault.seal("ada", "sarvam", "sk_abc_123").unwrap());
        assert_eq!(
            vault.open("ada", "sarvam", &body).as_deref(),
            Some("sk_abc_123")
        );
        assert_eq!(vault.open("bob", "sarvam", &body), None);
        assert_eq!(vault.open("ada", "openai", &body), None);
        assert_eq!(
            Vault::new(&"t".repeat(32))
                .unwrap()
                .open("ada", "sarvam", &body),
            None
        );
        let mut changed = body.clone();
        *changed.last_mut().unwrap() ^= 1;
        for bad in [&changed[..], &body[..9], &[]] {
            assert_eq!(vault.open("ada", "sarvam", bad), None);
        }
    }
}
