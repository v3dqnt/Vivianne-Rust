//! The token Supabase Realtime and the database take, signed by the hub.
//!
//! The provider's own tokens cannot be used there: Clerk's OAuth tokens carry no `role` claim, so Supabase treats them
//! as anonymous. So the hub, which already knows who signed in (its own session token), signs a short token for that
//! person, with a key Supabase has been told to trust (Supabase, JWT Signing Keys, an imported ES256 key).
//!
//! **The key is as strong as Supabase's own service key.** Anything signed with it that Supabase accepts gets whatever
//! the `role` claim says, so a leaked key could sign `service_role` and skip every row-level rule. That is why nothing
//! here lets a caller choose a claim: the role and audience are constants, the subject is the session's own user, and
//! the lifetime is fixed and short. The key is only ever read from the environment, and never logged.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair as _};
use serde_json::{Value, json};

use crate::sessions::valid_user;

/// The only role a token from here ever has. Not a parameter.
const ROLE: &str = "authenticated";
/// How long a token is good for. The app asks again before it ends.
pub const LIFETIME_SECONDS: u64 = 15 * 60;
const ISSUER: &str = "vivianne-hub";

/// Where `d` sits in the PKCS#8 that `ring` makes for P-256 (its fixed template: 36 bytes of header, then the key).
const PKCS8_SCALAR: std::ops::Range<usize> = 36..68;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum KeyError {
    #[error("the realtime key is not a private ES256 (P-256) JSON Web Key")]
    NotAKey,
    #[error("the realtime key has no `kid`, and Supabase finds a key by it")]
    NoKeyId,
}

/// The hub's signing key.
pub struct Minter {
    pair: EcdsaKeyPair,
    kid: String,
    rng: SystemRandom,
}

impl std::fmt::Debug for Minter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the key.
        f.debug_struct("Minter")
            .field("kid", &self.kid)
            .finish_non_exhaustive()
    }
}

fn part(jwk: &Value, name: &str, length: usize) -> Result<Vec<u8>, KeyError> {
    let bytes = jwk[name]
        .as_str()
        .and_then(|v| B64.decode(v).ok())
        .ok_or(KeyError::NotAKey)?;
    (bytes.len() == length)
        .then_some(bytes)
        .ok_or(KeyError::NotAKey)
}

impl Minter {
    /// From a private JWK: `{"kty":"EC","crv":"P-256","d":…,"x":…,"y":…,"kid":…}`.
    ///
    /// # Errors
    /// It is not that, or its key parts don't belong together, or it has no `kid`.
    pub fn from_jwk(text: &str) -> Result<Self, KeyError> {
        let jwk: Value = serde_json::from_str(text).map_err(|_| KeyError::NotAKey)?;
        if jwk["kty"] != "EC" || jwk["crv"] != "P-256" {
            return Err(KeyError::NotAKey);
        }
        let kid = jwk["kid"]
            .as_str()
            .filter(|k| !k.is_empty() && k.len() <= 128)
            .ok_or(KeyError::NoKeyId)?
            .to_owned();
        let (d, x, y) = (
            part(&jwk, "d", 32)?,
            part(&jwk, "x", 32)?,
            part(&jwk, "y", 32)?,
        );
        let public = [&[4_u8][..], &x, &y].concat();
        let rng = SystemRandom::new();
        let pair = EcdsaKeyPair::from_private_key_and_public_key(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            &d,
            &public,
            &rng,
        )
        .map_err(|_| KeyError::NotAKey)?;
        Ok(Self { pair, kid, rng })
    }

    /// A token for `user`, good until the returned second.
    ///
    /// # Errors
    /// `user` is not a plain id, or signing failed.
    pub fn mint(&self, user: &str, now_ms: u64) -> Result<(String, u64), String> {
        if !valid_user(user) {
            return Err("not a user id".to_owned());
        }
        let issued = now_ms / 1000;
        let expires = issued + LIFETIME_SECONDS;
        let header = json!({ "alg": "ES256", "typ": "JWT", "kid": self.kid });
        let claims = json!({
            "iss": ISSUER,
            "aud": ROLE,
            "role": ROLE,
            "sub": user,
            "iat": issued,
            "exp": expires,
        });
        let signing_input = format!(
            "{}.{}",
            B64.encode(header.to_string()),
            B64.encode(claims.to_string())
        );
        let signature = self
            .pair
            .sign(&self.rng, signing_input.as_bytes())
            .map_err(|_| "signing failed".to_owned())?;
        Ok((
            format!("{signing_input}.{}", B64.encode(signature.as_ref())),
            expires,
        ))
    }
}

/// A new key: its private JWK (to keep secret) and its public JWK (what Supabase can be shown), under `kid`.
///
/// # Errors
/// The system's randomness failed.
pub fn generate(kid: &str) -> Result<(String, String), String> {
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
        .map_err(|_| "no randomness".to_owned())?;
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
        .map_err(|_| "ring made a key it can't read".to_owned())?;
    let public = pair.public_key().as_ref();
    let (x, y) = (&public[1..33], &public[33..65]);
    let d = pkcs8
        .as_ref()
        .get(PKCS8_SCALAR)
        .ok_or("the key is not the shape this expects")?;
    let private = json!({
        "kty": "EC", "crv": "P-256", "alg": "ES256", "use": "sig", "key_ops": ["sign", "verify"],
        "kid": kid, "x": B64.encode(x), "y": B64.encode(y), "d": B64.encode(d),
    });
    let shown = json!({
        "kty": "EC", "crv": "P-256", "alg": "ES256", "use": "sig", "key_ops": ["verify"],
        "kid": kid, "x": B64.encode(x), "y": B64.encode(y),
    });
    // The scalar was read from where ring keeps it: prove that by signing with the JWK and checking the result.
    let again = Minter::from_jwk(&private.to_string()).map_err(|e| e.to_string())?;
    again.mint("check", 0)?;
    Ok((private.to_string(), shown.to_string()))
}

#[cfg(test)]
#[path = "realtime_tests.rs"]
mod tests;
