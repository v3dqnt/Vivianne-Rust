//! Sending a profile picture to the address the service handed out (`POST /v1/me/picture`). That address came from the
//! service, so it is held to the same rules as any from outside: a plain public `https` one, no redirect followed, a size
//! limit, and the bytes must be a picture of a kind the profile takes.

use std::time::Duration;

use crate::avatar::{MAX_BYTES, check, sniff};

const TIMEOUT: Duration = Duration::from_secs(60);

/// The `Content-Type` for a picture's extension.
fn media(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "image/gif",
    }
}

/// Sends `bytes` to `address` with `PUT`.
///
/// # Errors
/// The address is not allowed, the bytes are not a picture this app takes or are too large, or the storage refused them.
pub async fn upload(address: &str, bytes: Vec<u8>) -> Result<(), String> {
    let url = check(address)?;
    if bytes.len() > MAX_BYTES {
        return Err("the picture is too large".to_owned());
    }
    let ext = sniff(&bytes).ok_or("that is not a picture this app takes")?;
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let reply = client
        .put(url)
        .header("content-type", media(ext))
        .header("cache-control", "max-age=31536000")
        .body(bytes)
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if reply.status().is_success() {
        Ok(())
    } else {
        Err(format!("the picture was not accepted ({})", reply.status()))
    }
}
