//! Whose word an order is: each phone signs with a key of its own, and the service says which phones are the person's
//! (`docs/plans/phone-jobs.md`). And the small things secrets are made and kept with here.

use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use serde_json::{Value, json};
use vivianne_ai::ai::auth::{ApiKeyCredential, Credential, CredentialStore as _};
use vivianne_ai::ai::keychain_store::KeychainCredentialStore;
use vivianne_projects::jobs::{Device, Signed};
use vivianne_projects::jobs::{MOST_FILE_BYTES, MOST_FILES, NewJob, Order, order_words};

/// Letters and digits nobody mixes up (Crockford's base32).
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[must_use]
pub(super) fn letters(bytes: &[u8]) -> String {
    let (mut out, mut held, mut bits) = (String::new(), 0_u32, 0);
    for byte in bytes {
        held = (held << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(LETTERS[(held >> bits) as usize & 31]));
        }
        held &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(char::from(LETTERS[(held << (5 - bits)) as usize & 31]));
    }
    out
}

/// What somebody typed, as it is used: no spaces or dashes, capitals, and the lookalikes put right.
#[must_use]
pub(super) fn plain(typed: &str) -> String {
    typed
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect()
}

/// In groups of `size`, for reading aloud and typing.
#[must_use]
pub(super) fn grouped(code: &str, size: usize) -> String {
    let all: Vec<char> = code.chars().collect();
    let groups: Vec<String> = all.chunks(size).map(|g| g.iter().collect()).collect();
    groups.join("-")
}

pub(super) fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    aws_lc_rs::rand::fill(&mut bytes).map_err(|_| "no random numbers on this computer")?;
    Ok(bytes)
}

#[must_use]
pub(super) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    (text.len().is_multiple_of(2) && text.is_ascii()).then_some(())?;
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

/// The device that signed `words`, if it is one of the person's.
#[must_use]
pub(super) fn signer<'a>(devices: &'a [Device], words: &str, signed: &str) -> Option<&'a Device> {
    let signed = Signed::read(signed)?;
    let device = devices.iter().find(|d| d.id == signed.device)?;
    let key = UnparsedPublicKey::new(&ED25519, unhex(&device.key)?);
    key.verify(words.as_bytes(), &unhex(signed.signature)?)
        .is_ok()
        .then_some(device)
}

/// Whether secrets go in the keychain. A home of its own (a cloud machine's, a test's) keeps its own, in a file only
/// this user can read.
fn in_keychain() -> bool {
    std::env::var_os("VIV_HOME").is_none() && KeychainCredentialStore::is_available()
}

/// The entry holding this computer's name to the service, which outlives `~/.viv`.
const WORKER: &str = "worker-id";

/// The name kept outside `~/.viv`. `Err` when it could not be asked, which is not the same as there being none.
pub(super) fn kept_id() -> Result<Option<String>, String> {
    if !in_keychain() {
        return Ok(None);
    }
    Ok(match KeychainCredentialStore::read_blocking(WORKER)? {
        Some(Credential::ApiKey(kept)) => kept.key,
        _ => None,
    })
}

pub(super) fn keep_id(id: &str) -> Result<(), String> {
    if !in_keychain() {
        return Ok(());
    }
    let credential = Credential::ApiKey(ApiKeyCredential {
        kind: "api_key".to_owned(),
        key: Some(id.to_owned()),
        env: None,
    });
    KeychainCredentialStore::write_blocking(WORKER, &credential)
}

/// This computer's name: the one in `~/.viv`, else the one kept from before, else a new one. Never a new one while the
/// kept one cannot be asked for, which would put this computer on the account twice.
pub(super) fn settle_id(
    in_file: &str,
    kept: impl FnOnce() -> Result<Option<String>, String>,
    keep: impl FnOnce(&str) -> Result<(), String>,
) -> Result<String, String> {
    if !in_file.is_empty() {
        return Ok(in_file.to_owned());
    }
    if let Some(id) = kept()?.filter(|id| !id.is_empty()) {
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().to_string();
    // Without a place to keep it, it lasts as long as `~/.viv` does.
    if let Err(why) = keep(&id) {
        vivianne_core::debuglog::log("work", why);
    }
    Ok(id)
}

/// Keeps a provider's key where the app looks for it, or takes it away.
pub(super) async fn keep_key(provider: &str, key: Option<&str>) -> Result<(), String> {
    if vivianne_ai::held_keys::is_on() {
        vivianne_ai::held_keys::hold(provider, key);
        return Ok(());
    }
    if !in_keychain() {
        let path = vivianne_ai::paths::viv_agent_dir()?.join("auth.json");
        let mut all: Value = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}));
        match (key, all.as_object_mut()) {
            (Some(key), _) => all[provider] = json!({ "type": "api_key", "key": key }),
            (None, Some(all)) => drop(all.remove(provider)),
            (None, None) => {}
        }
        return write_private(&path, &all.to_string());
    }
    let store = KeychainCredentialStore::new();
    let Some(key) = key else {
        return store.delete(provider).await;
    };
    let credential = Credential::ApiKey(ApiKeyCredential {
        kind: "api_key".to_owned(),
        key: Some(key.to_owned()),
        env: None,
    });
    store
        .modify(
            provider,
            Box::new(move |_| Box::pin(async move { Some(credential) })),
        )
        .await
        .map(drop)
}

/// Writes a file that only this user can read.
pub(super) fn write_private(path: &std::path::Path, text: &str) -> Result<(), String> {
    use std::io::Write as _;
    let beside = path.with_extension("new");
    let _ = std::fs::remove_file(&beside);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&beside)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .and_then(|()| std::fs::rename(&beside, path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The order, if one of the person's `devices` sent it and it may be done by `worker`.
pub(super) fn check<'a>(
    devices: &'a [Device],
    worker: &str,
    new: &NewJob,
) -> Result<(Order, &'a Device), String> {
    let from = signer(devices, &order_words(&new.order), &new.mac).ok_or(
        "It did not come from a phone that is signed in to your account, so nothing was done. Sign out and in again on the phone.",
    )?;
    let order: Order =
        serde_json::from_str(&new.order).map_err(|_| "The job could not be read.".to_owned())?;
    let size = order
        .files
        .iter()
        .fold(0_u64, |n, f| n.saturating_add(f.size));
    let plain = |id: &str| {
        !id.is_empty()
            && id.len() <= 64
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    if !plain(&order.id) || !plain(&order.chat) {
        return Err("The job could not be read.".to_owned());
    }
    if order.files.len() > MOST_FILES || size > MOST_FILE_BYTES {
        return Err("Too many files came with it.".to_owned());
    }
    // The service cannot hand it to another one either.
    if order.worker.as_ref().is_some_and(|only| only != worker) {
        return Err("It was meant for another computer.".to_owned());
    }
    Ok((order, from))
}

#[cfg(test)]
pub(in crate::work) mod tests {
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _};

    use super::*;

    fn pair(seed: u8) -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
    }

    /// A phone whose key is made from `seed`.
    pub fn phone(id: &str, seed: u8) -> Device {
        Device {
            id: id.to_owned(),
            name: "Phone".to_owned(),
            key: hex(pair(seed).public_key().as_ref()),
            since: 0,
        }
    }

    /// `words` signed as that phone does it.
    pub fn sign(id: &str, seed: u8, words: &str) -> String {
        format!("{id}.{}", hex(pair(seed).sign(words.as_bytes()).as_ref()))
    }

    #[test]
    fn letters_are_grouped_and_read_back_however_they_were_typed() {
        let code = letters(&[0xff; 16]);
        assert_eq!(plain(&grouped(&code, 5).to_lowercase()), code);
        assert_eq!(plain("o1-il"), "0111");
        assert_eq!(letters(&[0, 0, 0, 0, 1]), "00000001");
    }

    #[test]
    fn only_a_device_of_the_persons_signs_and_for_every_letter() {
        // The phone's own test holds it to the same signature.
        let words = "viv-job\n{\"id\":\"a\"}";
        let made = "p.d02124ae3e2ed7770610bff63d3d37a6a0c60f88c5cda8c6b33e4a41ae23a084e537f1533c67ff7d8a3b4886f71b783503bb50bb3dcee2e7f2c26cc3bf8f2a0b";
        assert_eq!(sign("p", 7, words), made);
        let mine = [phone("other", 8), phone("p", 7)];
        assert_eq!(signer(&mine, words, made).map(|d| d.id.as_str()), Some("p"));
        assert!(signer(&mine, "viv-job\n{\"id\":\"b\"}", made).is_none());
        assert!(signer(&mine[..1], words, made).is_none(), "a removed one");
        assert!(signer(&[phone("p", 8)], words, made).is_none());
        for bad in [
            "",
            "p",
            "p.",
            &made[2..],
            &made[..100],
            &made.replace("p.", "other."),
        ] {
            assert!(signer(&mine, words, bad).is_none(), "{bad}");
        }
    }
}

#[cfg(test)]
mod id_tests {
    use super::settle_id;

    #[test]
    fn a_wiped_home_finds_the_same_name_and_an_unreadable_one_mints_none() {
        let kept = std::cell::RefCell::new(None::<String>);
        let settle = |file: &str| {
            settle_id(
                file,
                || Ok(kept.borrow().clone()),
                |id| {
                    *kept.borrow_mut() = Some(id.to_owned());
                    Ok(())
                },
            )
        };
        let first = settle("").unwrap();
        assert_eq!(settle("").unwrap(), first, "the home was wiped");
        assert_eq!(settle("written").unwrap(), "written");
        let failed = settle_id(
            "",
            || Err("locked".to_owned()),
            |_| panic!("nothing is kept"),
        );
        assert_eq!(failed, Err("locked".to_owned()));
    }
}
