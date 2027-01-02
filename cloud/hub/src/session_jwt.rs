//! Signing in from the website: the person is already signed in there (Clerk), and the browser holds a short session
//! token Clerk signed. The hub checks that token against the provider's published keys and trades it for its own
//! short token, so the website can read and change the same page the app does. No secret key of Clerk's is needed,
//! and nothing from the token is kept.

use std::sync::Mutex;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::Url;
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use serde_json::Value;

use crate::signin::Failed;

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_KEYS_REPLY: usize = 64 * 1024;
const MAX_TOKEN: usize = 4096;
/// The keys are read again after this long, and at most this often when a token names one that is not known.
const KEYS_LIFETIME_MS: u64 = 60 * 60 * 1000;
const RETRY_MS: u64 = 60 * 1000;
/// A clock a little off is not a reason to refuse.
const LEEWAY_S: u64 = 10;

#[derive(Debug, Clone)]
struct Key {
    id: String,
    modulus: Vec<u8>,
    exponent: Vec<u8>,
}

#[derive(Debug, Default)]
struct Keys {
    list: Vec<Key>,
    read_at: Option<u64>,
    tried_at: u64,
}

/// Checks Clerk session tokens: signed by the provider's key, from this issuer, not expired, and issued to one of the
/// site's own origins (`azp`), so a token minted for some other site is no good here.
#[derive(Debug)]
pub struct SessionVerifier {
    issuer: String,
    origins: Vec<String>,
    keys_at: Url,
    client: reqwest::Client,
    keys: Mutex<Keys>,
}

impl SessionVerifier {
    /// # Errors
    /// The issuer is not an `https` address, or no origin is an `https` address.
    pub fn new(issuer: &str, origins: &[String]) -> Result<Self, String> {
        let issuer = issuer.trim().trim_end_matches('/').to_owned();
        let url = Url::parse(&issuer)
            .ok()
            .filter(|u| u.scheme() == "https" && u.host_str().is_some() && u.username().is_empty())
            .ok_or("the sign-in issuer is an https address")?;
        let origins: Vec<String> = origins
            .iter()
            .map(|o| o.trim().trim_end_matches('/').to_owned())
            .filter(|o| !o.is_empty())
            .collect();
        if origins.is_empty()
            || origins
                .iter()
                .any(|o| !o.starts_with("https://") || o.matches('/').count() != 2)
        {
            return Err(
                "the website's origins are https addresses with no path, like https://www.ninesi.xyz".to_owned(),
            );
        }
        let keys_at =
            Url::parse(&format!("{issuer}/.well-known/jwks.json")).map_err(|e| e.to_string())?;
        debug_assert_eq!(url.origin(), keys_at.origin());
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            issuer,
            origins,
            keys_at,
            client,
            keys: Mutex::new(Keys::default()),
        })
    }

    /// Who the token says it is, when it passes every check. `now` is in milliseconds.
    ///
    /// # Errors
    /// `Refused` for a token that is wrong in any way; `Unavailable` when the provider's keys cannot be read.
    pub async fn verify(&self, token: &str, now: u64) -> Result<String, Failed> {
        let parts = Parts::of(token).ok_or(Failed::Refused)?;
        let key = self.key(&parts.key_id, now).await?;
        RsaPublicKeyComponents {
            n: key.modulus,
            e: key.exponent,
        }
        .verify(
            &RSA_PKCS1_2048_8192_SHA256,
            parts.signed.as_bytes(),
            &parts.signature,
        )
        .map_err(|_| Failed::Refused)?;
        check_claims(&parts.claims, &self.issuer, &self.origins, now / 1000).ok_or(Failed::Refused)
    }

    async fn key(&self, id: &str, now: u64) -> Result<Key, Failed> {
        let (known, stale, may_retry) = {
            let keys = self.keys.lock().map_err(|_| Failed::Unavailable)?;
            let known = keys.list.iter().find(|k| k.id == id).cloned();
            let stale = keys
                .read_at
                .is_none_or(|at| now.saturating_sub(at) > KEYS_LIFETIME_MS);
            (known, stale, now.saturating_sub(keys.tried_at) > RETRY_MS)
        };
        if let Some(key) = known
            && !stale
        {
            return Ok(key);
        }
        if !may_retry {
            return known_or_refused(None);
        }
        self.keys.lock().map_err(|_| Failed::Unavailable)?.tried_at = now;
        let list = self.read_keys().await?;
        let found = list.iter().find(|k| k.id == id).cloned();
        let mut keys = self.keys.lock().map_err(|_| Failed::Unavailable)?;
        keys.list = list;
        keys.read_at = Some(now);
        known_or_refused(found)
    }

    async fn read_keys(&self) -> Result<Vec<Key>, Failed> {
        let unavailable = |e: reqwest::Error| {
            eprintln!("viv-hub: session keys: {}", e.without_url());
            Failed::Unavailable
        };
        let mut reply = self
            .client
            .get(self.keys_at.clone())
            .send()
            .await
            .map_err(unavailable)?;
        if !reply.status().is_success() {
            eprintln!(
                "viv-hub: session keys: the provider answered {}",
                reply.status()
            );
            return Err(Failed::Unavailable);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = reply.chunk().await.map_err(unavailable)? {
            if bytes.len() + chunk.len() > MAX_KEYS_REPLY {
                return Err(Failed::Unavailable);
            }
            bytes.extend_from_slice(&chunk);
        }
        let document: Value = serde_json::from_slice(&bytes).map_err(|_| Failed::Unavailable)?;
        Ok(read_keys(&document))
    }

    /// For tests: the keys already read.
    #[cfg(test)]
    fn with_keys(self, list: Vec<Key>, now: u64) -> Self {
        *self.keys.lock().expect("lock") = Keys {
            list,
            read_at: Some(now),
            tried_at: now,
        };
        self
    }
}

fn known_or_refused(found: Option<Key>) -> Result<Key, Failed> {
    found.ok_or(Failed::Refused)
}

/// The RSA signing keys of a key set (`RS256` ones only).
fn read_keys(document: &Value) -> Vec<Key> {
    let part = |key: &Value, name: &str| {
        key[name]
            .as_str()
            .and_then(|text| URL_SAFE_NO_PAD.decode(text).ok())
            .filter(|bytes| !bytes.is_empty())
    };
    document["keys"]
        .as_array()
        .map(|keys| {
            keys.iter()
                .filter(|k| k["kty"] == "RSA" && k["use"].as_str().is_none_or(|u| u == "sig"))
                .filter_map(|k| {
                    Some(Key {
                        id: k["kid"].as_str()?.to_owned(),
                        modulus: part(k, "n")?,
                        exponent: part(k, "e")?,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

struct Parts {
    key_id: String,
    claims: Value,
    signed: String,
    signature: Vec<u8>,
}

impl Parts {
    /// A compact token split and read, with the algorithm fixed: `RS256` and nothing else, so a token cannot choose
    /// a weaker way to be checked.
    fn of(token: &str) -> Option<Self> {
        if token.len() > MAX_TOKEN {
            return None;
        }
        let mut parts = token.split('.');
        let (header, claims, signature) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        let read = |text: &str| -> Option<Value> {
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(text).ok()?).ok()
        };
        let header = read(header)?;
        if header["alg"] != "RS256" {
            return None;
        }
        Some(Self {
            key_id: header["kid"].as_str()?.to_owned(),
            claims: read(claims)?,
            signed: format!("{}.{claims}", token.split('.').next()?),
            signature: URL_SAFE_NO_PAD.decode(signature).ok()?,
        })
    }
}

/// The subject, when the claims are from `issuer`, for one of `origins`, current at `now_s`, and name someone the
/// service can hold.
fn check_claims(claims: &Value, issuer: &str, origins: &[String], now_s: u64) -> Option<String> {
    if claims["iss"].as_str()?.trim_end_matches('/') != issuer {
        return None;
    }
    // Clerk names the page that asked in `azp`, and leaves it out for a phone app, which has no page. One that is
    // there must be ours: a token another site was given is no good here.
    match &claims["azp"] {
        Value::Null => {}
        azp => {
            let azp = azp.as_str()?.trim_end_matches('/');
            if !origins.iter().any(|o| o == azp) {
                return None;
            }
        }
    }
    if claims["exp"].as_u64()?.saturating_add(LEEWAY_S) < now_s {
        return None;
    }
    if claims["nbf"]
        .as_u64()
        .is_some_and(|nbf| nbf > now_s.saturating_add(LEEWAY_S))
    {
        return None;
    }
    let subject = claims["sub"].as_str()?;
    crate::sessions::valid_user(subject).then(|| subject.to_owned())
}

#[cfg(test)]
#[path = "session_jwt_tests.rs"]
mod tests;
