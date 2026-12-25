//! Provider keys and the pairing code, sealed on the person's computer for one cloud machine. The service carries the
//! parcel: it can neither open it nor make one the machine would open, because the secret half of what the machine
//! prints on its own console goes into the seal and never through the service.

use std::collections::BTreeMap;

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::agreement::{PrivateKey, UnparsedPublicKey, X25519, agree};
use aws_lc_rs::encoding::{AsBigEndian, Curve25519SeedBin};
use aws_lc_rs::{digest, hkdf};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use vivianne_ai::ai::auth::{Credential, CredentialStore as _};

use super::secrets::{grouped, letters, plain, random, write_private};

/// 80 bits: each half of what the machine prints.
const HALF: usize = 10;
const HALF_LETTERS: usize = 16;

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Contents {
    pub code: String,
    /// By provider.
    pub keys: BTreeMap<String, String>,
}

/// A cloud machine's own key pair and the secret that goes with it.
pub(super) struct Lock {
    private: PrivateKey,
    pub public: Vec<u8>,
    secret: [u8; HALF],
}

fn broken<E>(_: E) -> String {
    "the machine's key could not be used".to_owned()
}

fn fingerprint(public: &[u8]) -> String {
    letters(&digest::digest(&digest::SHA256, public).as_ref()[..HALF])
}

fn seal_key(shared: &[u8], secret: &[u8], from: &[u8], to: &[u8]) -> Result<LessSafeKey, String> {
    let mut key = [0; 32];
    hkdf::Salt::new(hkdf::HKDF_SHA256, secret)
        .extract(shared)
        .expand(&[b"viv-parcel", from, to], hkdf::HKDF_SHA256)
        .and_then(|okm| okm.fill(&mut key))
        .map_err(broken)?;
    Ok(LessSafeKey::new(
        UnboundKey::new(&AES_256_GCM, &key).map_err(broken)?,
    ))
}

/// Each key is made for one parcel, so its one nonce is never used twice.
fn nonce() -> Nonce {
    Nonce::assume_unique_for_key([0; 12])
}

impl Lock {
    fn from(seed: &[u8], secret: [u8; HALF]) -> Result<Self, String> {
        let private = PrivateKey::from_private_key(&X25519, seed).map_err(broken)?;
        let public = private.compute_public_key().map_err(broken)?;
        Ok(Self {
            public: public.as_ref().to_vec(),
            private,
            secret,
        })
    }

    pub fn new() -> Result<Self, String> {
        Self::from(&random::<32>()?, random()?)
    }

    /// This machine's own, made the first time.
    pub fn of_this_machine() -> Result<Self, String> {
        let path = super::home()?.join("box-key");
        if let Ok(text) = std::fs::read_to_string(&path) {
            let bytes = STANDARD.decode(text.trim()).map_err(broken)?;
            let (seed, secret) = bytes.split_at_checked(32).ok_or_else(|| broken(()))?;
            return Self::from(seed, secret.try_into().map_err(broken)?);
        }
        let new = Self::new()?;
        let seed: Curve25519SeedBin<'_> = new.private.as_be_bytes().map_err(broken)?;
        let bytes = [seed.as_ref(), &new.secret].concat();
        write_private(&path, &STANDARD.encode(bytes))?;
        Ok(new)
    }

    pub fn public_text(&self) -> String {
        STANDARD.encode(&self.public)
    }

    /// What the machine prints for the person to give their own computer.
    pub fn shown(&self) -> String {
        let both = fingerprint(&self.public) + &letters(&self.secret);
        grouped(&both, 4)
    }

    pub fn open(&self, parcel: &[u8]) -> Result<Contents, String> {
        let wrong =
            || "the keys were not sealed for this machine, so they were not used".to_owned();
        let (from, sealed) = parcel.split_at_checked(32).ok_or_else(wrong)?;
        let theirs = UnparsedPublicKey::new(&X25519, from);
        let key = agree(&self.private, theirs, broken(()), |shared| {
            seal_key(shared, &self.secret, from, &self.public)
        })?;
        let mut sealed = sealed.to_vec();
        let open = key
            .open_in_place(nonce(), Aad::empty(), &mut sealed)
            .map_err(|_| wrong())?;
        serde_json::from_slice(open).map_err(|_| wrong())
    }
}

/// The bytes of a secret of [`HALF_LETTERS`] letters.
fn unletter(text: &str) -> Option<Vec<u8>> {
    let all = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let (mut out, mut held, mut bits) = (Vec::new(), 0_u32, 0);
    for c in text.chars() {
        held = (held << 5) | u32::try_from(all.find(c)?).ok()?;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from(held >> bits).ok()?);
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// What the person typed from the machine's console.
pub(super) struct Typed {
    fingerprint: String,
    secret: Vec<u8>,
}

impl Typed {
    pub fn read(typed: &str) -> Result<Self, String> {
        let typed = plain(typed);
        let secret = typed
            .split_at_checked(HALF_LETTERS)
            .filter(|(_, rest)| rest.len() == HALF_LETTERS)
            .and_then(|(print, rest)| Some((print.to_owned(), unletter(rest)?)));
        let (fingerprint, secret) =
            secret.ok_or("Type all eight groups the cloud machine printed.")?;
        Ok(Self {
            fingerprint,
            secret,
        })
    }

    /// Whether `public` (in base64) is the key of the machine that printed this.
    pub fn is_for(&self, public: &str) -> bool {
        STANDARD
            .decode(public)
            .is_ok_and(|p| p.len() == 32 && fingerprint(&p) == self.fingerprint)
    }

    pub fn seal(&self, public: &str, contents: &Contents) -> Result<Vec<u8>, String> {
        if !self.is_for(public) {
            return Err("that is not the key of the machine that printed this".to_owned());
        }
        let to = STANDARD.decode(public).map_err(broken)?;
        let ours = PrivateKey::generate(&X25519).map_err(broken)?;
        let from = ours.compute_public_key().map_err(broken)?;
        let theirs = UnparsedPublicKey::new(&X25519, &to);
        let key = agree(&ours, theirs, broken(()), |shared| {
            seal_key(shared, &self.secret, from.as_ref(), &to)
        })?;
        let mut body = serde_json::to_vec(contents).map_err(|e| e.to_string())?;
        key.seal_in_place_append_tag(nonce(), Aad::empty(), &mut body)
            .map_err(broken)?;
        Ok([from.as_ref(), &body].concat())
    }
}

/// The keys saved here for `providers`: keys only. A sign-in to a subscription is never shared.
pub(super) async fn saved_keys(providers: &[String]) -> BTreeMap<String, String> {
    let store = vivianne_ai::host::SavedCredentials::default();
    let mut keys = BTreeMap::new();
    for provider in providers {
        if let Ok(Some(Credential::ApiKey(kept))) = store.read(provider).await
            && let Some(key) = kept.key.filter(|k| !k.trim().is_empty())
        {
            keys.insert(provider.clone(), key);
        }
    }
    keys
}

/// Keeps what a parcel held on this cloud machine, in the file it reads keys from.
pub(super) async fn unpack(contents: &Contents) -> Result<(), String> {
    let path = vivianne_ai::paths::viv_agent_dir()?.join("auth.json");
    let mut all: Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    for (provider, key) in &contents.keys {
        all[provider] = json!({ "type": "api_key", "key": key });
    }
    write_private(&path, &all.to_string())?;
    super::secrets::keep(&contents.code).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parcel_opens_only_where_it_was_meant_to_and_only_whole() {
        let machine = Lock::new().unwrap();
        let contents = Contents {
            code: "C".to_owned(),
            keys: [("openai".to_owned(), "sk-1".to_owned())].into(),
        };
        let typed = Typed::read(&machine.shown().to_lowercase()).unwrap();
        let public = machine.public_text();
        let sealed = typed.seal(&public, &contents).unwrap();
        assert_eq!(machine.open(&sealed).unwrap(), contents);

        let other = Lock::new().unwrap();
        assert!(other.open(&sealed).is_err());
        assert!(typed.seal(&other.public_text(), &contents).is_err());
        let mut changed = sealed.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(machine.open(&changed).is_err());
        assert!(machine.open(&sealed[..20]).is_err());
    }

    #[test]
    fn whoever_has_only_the_public_key_cannot_make_one_the_machine_opens() {
        let machine = Lock::new().unwrap();
        // The service knows the public key, so it can work out the first half; the second it can only guess.
        let guess = fingerprint(&machine.public) + &letters(&[7; HALF]);
        let forged = Typed::read(&guess)
            .unwrap()
            .seal(&machine.public_text(), &Contents::default())
            .unwrap();
        assert!(machine.open(&forged).is_err());
    }
}
