//! Where the service is and who the person is to it. The address is a user setting only (a repository can never set
//! it, R4.4); the token lives in the system keychain, filed under the address.

use std::net::IpAddr;

use vivianne_ai::ai::auth::{ApiKeyCredential, Credential, CredentialStore as _};
use vivianne_ai::ai::keychain_store::KeychainCredentialStore;

pub const SETTING: &str = "projects_hub_url";
/// The hosted service, used when none is saved. The `www` host: the bare domain redirects to it, and a redirect to
/// another host drops the token.
pub const DEFAULT_ADDRESS: &str = "https://www.ninesi.xyz/vivianne";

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

/// In a test run nothing but a service on this machine is ever spoken to, whatever the settings say.
///
/// # Errors
/// This is a test run and the address is elsewhere.
pub fn may_reach(address: &str) -> Result<(), String> {
    if !vivianne_ai::ai::keychain_store::offline() {
        return Ok(());
    }
    let url = reqwest::Url::parse(address).map_err(|e| e.to_string())?;
    if url.host_str() == Some("127.0.0.1") {
        Ok(())
    } else {
        Err("This is a test run: only a service at 127.0.0.1 is spoken to.".to_owned())
    }
}

/// The saved address, or the hosted service when none is saved. `None` when what was saved may not be used: it is
/// not quietly replaced by another service.
#[must_use]
pub fn address() -> Option<String> {
    chosen(vivianne_ai::host::settings_blocking()[SETTING].as_str())
}

fn chosen(saved: Option<&str>) -> Option<String> {
    check_address(
        saved
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(DEFAULT_ADDRESS),
    )
    .ok()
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

/// The token for the service at `address`: from the keychain, or on a machine without one from `agent/auth.json`.
///
/// # Errors
/// Neither has one and the keychain cannot be read.
pub async fn token(address: &str) -> Result<Option<String>, String> {
    may_reach(address)?;
    let kept = KeychainCredentialStore::new().read(&entry(address)).await;
    let found = match kept {
        Ok(Some(found)) => Some(found),
        // A test run has its own store and no other.
        other if vivianne_ai::ai::keychain_store::offline() => other?,
        other => match vivianne_ai::host::SavedCredentials::default()
            .read(&entry(address))
            .await?
        {
            Some(found) => Some(found),
            None => other?,
        },
    };
    Ok(found.and_then(|c| c.as_api_key().and_then(|k| k.key.clone())))
}

/// Writes the sign-in for `address` to a new file only this user can read, in the shape of `agent/auth.json`, for the
/// person's own cloud machine.
///
/// # Errors
/// Nobody is signed in, or there is a file already.
pub async fn export(address: &str, file: &std::path::Path) -> Result<(), String> {
    use std::io::Write as _;
    let token = token(address)
        .await?
        .ok_or("Sign in from Vivianne first.")?;
    let body = serde_json::json!({ entry(address): { "type": "api_key", "key": token } });
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(file)
        .and_then(|mut f| f.write_all(body.to_string().as_bytes()))
        .map_err(|e| format!("{}: {e}", file.display()))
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

    #[test]
    fn with_nothing_saved_the_hosted_service_is_used_and_a_bad_address_is_not_replaced() {
        assert_eq!(chosen(None).as_deref(), Some(DEFAULT_ADDRESS));
        assert_eq!(chosen(Some("  ")).as_deref(), Some(DEFAULT_ADDRESS));
        assert_eq!(
            chosen(Some("https://hub.example.test/")).as_deref(),
            Some("https://hub.example.test")
        );
        assert_eq!(chosen(Some("http://hub.example.test")), None);
    }
}
