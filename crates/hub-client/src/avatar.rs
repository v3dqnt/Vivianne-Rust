//! The picture a person signed in with, fetched once to keep on this machine (as their profile photo when they have
//! none). The address comes from the service, so it is held to the same rules as anything from outside: `https` only,
//! no redirect followed, a size limit, and the bytes must be a picture of a kind the profile takes.

use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);
/// The most taken. An avatar is small; this only stops a stream that never ends.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;

/// The file extension of `bytes` if they start like a PNG, JPEG, GIF or WebP file; the type a server claims is not
/// believed.
#[must_use]
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("webp"),
        _ => None,
    }
}

/// `address` as an address that may be fetched.
///
/// # Errors
/// It is not `https`, has a user name in it, or is not a web address at all.
pub fn check(address: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(address).map_err(|_| "not an address".to_owned())?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("a picture is fetched only from a plain https address".to_owned());
    }
    if !public_host(&url) {
        return Err("a picture is not fetched from this machine or a private network".to_owned());
    }
    Ok(url)
}

/// Whether the address names somewhere on the internet, not this machine or a private network. Only what can be told
/// from the address itself: a name that resolves to a private address is not caught here.
fn public_host(url: &reqwest::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse::<std::net::IpAddr>() {
        return is_public(ip);
    }
    let name = host.trim_end_matches('.').to_ascii_lowercase();
    let inside = |suffix: &str| name == suffix || name.ends_with(&format!(".{suffix}"));
    !["localhost", "local", "internal"].iter().any(|s| inside(s))
}

fn is_public(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            !(v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1])))
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public(IpAddr::V4(v4));
            }
            let first = v6.segments()[0];
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (first & 0xfe00) == 0xfc00
                || (first & 0xffc0) == 0xfe80)
        }
    }
}

/// The picture at `address`, and its extension.
///
/// # Errors
/// The address is not allowed, the server did not answer in time or with a picture, or it was too large.
pub async fn fetch(address: &str) -> Result<(Vec<u8>, &'static str), String> {
    let url = check(address)?;
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let mut reply = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if !reply.status().is_success() {
        return Err("the picture could not be fetched".to_owned());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = reply
        .chunk()
        .await
        .map_err(|e| e.without_url().to_string())?
    {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err("the picture is too large".to_owned());
        }
        bytes.extend_from_slice(&chunk);
    }
    let extension = sniff(&bytes).ok_or("that is not a picture this app takes")?;
    Ok((bytes, extension))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_bytes_decide_what_a_picture_is() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n...."), Some("png"));
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(sniff(b"GIF89a"), Some("gif"));
        assert_eq!(sniff(b"RIFF\x00\x00\x00\x00WEBPVP8 "), Some("webp"));
        for not in [
            &b"<svg xmlns=...>"[..],
            b"<html>",
            b"",
            b"MZ\x90\x00",
            b"RIFF\0\0\0\0WAVE",
        ] {
            assert_eq!(sniff(not), None, "{not:?}");
        }
    }

    #[test]
    fn only_a_plain_https_address_is_fetched() {
        assert!(check("https://img.clerk.com/a.png").is_ok());
        assert!(check("https://8.8.8.8/a.png").is_ok());
        for bad in [
            "http://img.clerk.com/a.png",
            "https://u:p@img.clerk.com/a.png",
            "file:///C:/secret.png",
            "ftp://x/y.png",
            "https://localhost/a.png",
            "https://127.0.0.1/a.png",
            "https://10.0.0.5/a.png",
            "https://192.168.1.1/a.png",
            "https://169.254.169.254/latest",
            "https://[::1]/a.png",
            "https://[::ffff:127.0.0.1]/a.png",
            "https://[fd00::1]/a.png",
            "https://printer.local/a.png",
            "nonsense",
        ] {
            assert!(check(bad).is_err(), "{bad}");
        }
    }
}
