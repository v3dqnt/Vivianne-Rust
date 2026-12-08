//! Checking that a GitHub webhook really came from GitHub: the `X-Hub-Signature-256` header is `sha256=` and the
//! HMAC-SHA256 of the raw body under the webhook secret. The comparison is constant-time (the hmac crate's `verify`).
//! The Vercel function applies this before it reads anything else in the request; it lives here so it is tested with
//! the project's other rules.

use hmac::{Hmac, Mac};
use sha2::Sha256;

/// The most a webhook body may weigh before it is refused unread.
pub const MAX_BODY: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bad {
    TooLarge,
    NoSecret,
    Header,
    Mismatch,
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2)
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

/// # Errors
/// The body is too large, the secret is empty, the header is not `sha256=` and 64 lowercase hex digits, or the
/// signature does not match.
pub fn verify_github(secret: &[u8], body: &[u8], header: &str) -> Result<(), Bad> {
    if body.len() > MAX_BODY {
        return Err(Bad::TooLarge);
    }
    if secret.is_empty() {
        return Err(Bad::NoSecret);
    }
    let sent = header
        .strip_prefix("sha256=")
        .filter(|h| h.len() == 64)
        .and_then(unhex)
        .ok_or(Bad::Header)?;
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).map_err(|_| Bad::NoSecret)?;
    mac.update(body);
    mac.verify_slice(&sent).map_err(|_| Bad::Mismatch)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The example in GitHub's own documentation for validating webhook deliveries.
    const SECRET: &[u8] = b"It's a Secret to Everybody";
    const BODY: &[u8] = b"Hello, World!";
    const GOOD: &str = "sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17";

    #[test]
    fn github_documented_example_passes() {
        assert_eq!(verify_github(SECRET, BODY, GOOD), Ok(()));
    }

    #[test]
    fn every_way_to_get_it_wrong_is_refused() {
        assert_eq!(
            verify_github(SECRET, b"Hello, World?", GOOD),
            Err(Bad::Mismatch)
        );
        assert_eq!(verify_github(b"another", BODY, GOOD), Err(Bad::Mismatch));
        assert_eq!(verify_github(b"", BODY, GOOD), Err(Bad::NoSecret));
        assert_eq!(verify_github(SECRET, BODY, ""), Err(Bad::Header));
        assert_eq!(
            verify_github(SECRET, BODY, &GOOD.replace("sha256=", "sha1=")),
            Err(Bad::Header)
        );
        assert_eq!(
            verify_github(SECRET, BODY, &GOOD[..GOOD.len() - 2]),
            Err(Bad::Header)
        );
        assert_eq!(
            verify_github(SECRET, BODY, &GOOD.to_uppercase()),
            Err(Bad::Header)
        );
        assert_eq!(
            verify_github(SECRET, BODY, &format!("sha256={}", "z".repeat(64))),
            Err(Bad::Header)
        );
        let flipped = GOOD.replace("757107ea", "757107eb");
        assert_eq!(verify_github(SECRET, BODY, &flipped), Err(Bad::Mismatch));
        assert_eq!(
            verify_github(SECRET, &vec![0; MAX_BODY + 1], GOOD),
            Err(Bad::TooLarge)
        );
    }
}
