//! Where the service is and who the person is to it. The address is a user setting only (a repository can never set
//! it, R4.4) with no default; the token lives in the system keychain, filed under the address.

use std::net::IpAddr;

use vivianne_ai::ai::auth::{ApiKeyCredential, Credential, CredentialStore as _};
use vivianne_ai::ai::keychain_store::KeychainCredentialStore;

pub const SETTING: &str = "projects_hub_url";

/// The address as it is kept: `https://`, or `http://` to this machine only; no user name, query or fragment.
///
/// # Errors
/// Says what is wrong with it.
pub fn check_address(text: &str) -> Result<String, String> {
    let url = reqwest::Url::parse(text.trim())
        .map_err(|_| "That is not an address like https://host.".to_owned())?;
    let host = url.host_str().ok_or("The address has no host.")?;
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let local = host == "localhost" || bare.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
    match url.scheme() {
        "https" => {}
        "http" if local => {}
        "http" => {
            return Err(
                "Use https://. Plain http:// is only for a service on this machine.".to_owned(),
            );
        }
        _ => return Err("The address must start with https://.".to_owned()),
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(
            "Leave the user name out of the address; the token is asked for separately.".to_owned(),
        );
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("The address ends at its path.".to_owned());
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

/// The saved address, if there is one that may still be used.
#[must_use]
pub fn address() -> Option<String> {
    let settings = vivianne_ai::host::settings_blocking();
    check_address(settings[SETTING].as_str()?).ok()
}

/// # Errors
/// The settings file cannot be written.
pub async fn save_address(address: &str) -> Result<(), String> {
    let address = address.to_owned();
    vivianne_ai::host::update_settings(move |s| s[SETTING] = address.into()).await
}

fn entry(address: &str) -> String {
    format!("viv-hub:{address}")
}

/// The token for the service at `address`.
///
/// # Errors
/// The keychain cannot be read.
pub async fn token(address: &str) -> Result<Option<String>, String> {
    let found = KeychainCredentialStore::new().read(&entry(address)).await?;
    Ok(found.and_then(|c| c.as_api_key().and_then(|k| k.key.clone())))
}

/// Keeps `token` for `address`; `None` forgets it.
///
/// # Errors
/// The keychain cannot be written.
pub async fn save_token(address: &str, token: Option<&str>) -> Result<(), String> {
    let store = KeychainCredentialStore::new();
    let Some(token) = token else {
        return store.delete(&entry(address)).await;
    };
    let credential = Credential::ApiKey(ApiKeyCredential {
        kind: "api_key".to_owned(),
        key: Some(token.trim().to_owned()),
        env: None,
    });
    store
        .modify(
            &entry(address),
            Box::new(move |_| Box::pin(async move { Some(credential) })),
        )
        .await
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_goes_only_over_tls_or_to_this_machine() {
        for good in [
            "https://hub.example.com/",
            "http://127.0.0.1:8787",
            "http://localhost:8787",
            "http://[::1]:8787",
        ] {
            assert!(check_address(good).is_ok(), "{good}");
        }
        assert_eq!(
            check_address(" https://x.test/api/ ").as_deref(),
            Ok("https://x.test/api")
        );
        for bad in [
            "http://hub.example.com",
            "http://127.0.0.1.example.com",
            "ftp://x.test",
            "https://me:secret@x.test",
            "https://x.test/?a=1",
            "hub.example.com",
            "",
        ] {
            assert!(check_address(bad).is_err(), "{bad}");
        }
    }
}
