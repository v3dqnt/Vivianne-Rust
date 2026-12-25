//! The pairing code: what makes an order from the phone the person's and nobody else's. The service carries orders and
//! never sees the code (`docs/plans/phone-jobs.md`).

use std::path::PathBuf;

use aws_lc_rs::hmac;
use vivianne_ai::ai::auth::{ApiKeyCredential, Credential, CredentialStore as _};
use vivianne_ai::ai::keychain_store::KeychainCredentialStore;

/// Letters and digits nobody mixes up (Crockford's base32).
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const ENTRY: &str = "viv-work:pairing";
/// 128 bits.
const CODE_LETTERS: usize = 26;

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

/// Whether `mac` is the person's code for `words`. Takes as long whichever way it goes.
#[must_use]
pub(super) fn signed(code: &str, words: &str, mac: &str) -> bool {
    let key = hmac::Key::new(hmac::HMAC_SHA256, code.as_bytes());
    unhex(mac).is_some_and(|tag| hmac::verify(&key, words.as_bytes(), &tag).is_ok())
}

/// The code for `words`, as the phone makes it.
#[cfg(test)]
pub(super) fn sign(code: &str, words: &str) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, code.as_bytes());
    hex(hmac::sign(&key, words.as_bytes()).as_ref())
}

fn file() -> Result<PathBuf, String> {
    Ok(super::home()?.join("pairing"))
}

/// Whether secrets go in the keychain. A home of its own (a cloud machine's, a test's) keeps its own, in a file only
/// this user can read.
fn in_keychain() -> bool {
    std::env::var_os("VIV_HOME").is_none() && KeychainCredentialStore::is_available()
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

/// The pairing code, if this computer has one.
pub async fn code() -> Option<String> {
    let found = if in_keychain() {
        let kept = KeychainCredentialStore::new().read(ENTRY).await.ok()??;
        kept.as_api_key()?.key.clone()?
    } else {
        std::fs::read_to_string(file().ok()?).ok()?
    };
    let found = plain(&found);
    (found.len() == CODE_LETTERS).then_some(found)
}

/// Keeps `typed` as the pairing code.
///
/// # Errors
/// It is not a pairing code, or it cannot be kept.
pub async fn keep(typed: &str) -> Result<(), String> {
    let code = plain(typed);
    if code.len() != CODE_LETTERS || !code.bytes().all(|b| LETTERS.contains(&b)) {
        return Err(format!(
            "A pairing code has {CODE_LETTERS} letters and digits."
        ));
    }
    if !in_keychain() {
        return write_private(&file()?, &code);
    }
    let credential = Credential::ApiKey(ApiKeyCredential {
        kind: "api_key".to_owned(),
        key: Some(code),
        env: None,
    });
    KeychainCredentialStore::new()
        .modify(
            ENTRY,
            Box::new(move |_| Box::pin(async move { Some(credential) })),
        )
        .await
        .map(drop)
}

/// Makes a new pairing code and keeps it. A phone with the old one has to be given this one.
///
/// # Errors
/// It cannot be kept.
pub async fn new_code() -> Result<String, String> {
    let code = letters(&random::<16>()?);
    keep(&code).await?;
    Ok(code)
}

/// The code as it is shown to the person.
#[must_use]
pub fn shown(code: &str) -> String {
    grouped(code, 5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_reads_back_however_it_was_typed() {
        let code = letters(&[0xff; 16]);
        assert_eq!(code.len(), CODE_LETTERS);
        assert_eq!(plain(&shown(&code).to_lowercase()), code);
        assert_eq!(plain("o1-il"), "0111");
        assert_eq!(letters(&[0, 0, 0, 0, 1]), "00000001");
    }

    #[test]
    fn a_signature_is_the_standard_one_and_covers_every_letter() {
        // RFC 4231, test case 2, so the phone's own HMAC can be held to the same line.
        let mac = "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843";
        assert_eq!(sign("Jefe", "what do ya want for nothing?"), mac);
        assert!(signed("Jefe", "what do ya want for nothing?", mac));
        assert!(!signed("Jefe", "what do ya want for nothing!", mac));
        assert!(!signed("jefe", "what do ya want for nothing?", mac));
        for bad in ["", "zz", "5bd", &mac[..62], "é"] {
            assert!(
                !signed("Jefe", "what do ya want for nothing?", bad),
                "{bad}"
            );
        }
    }
}
