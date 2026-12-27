#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::unwrap_used,
    clippy::expect_used,
    missing_debug_implementations
)]
//! Where connection secrets live: the OS keychain (Windows Credential
//! Manager, macOS Keychain, Secret Service), one entry per key. If the
//! keychain can't be reached, a file in Vivianne's home, readable only by the
//! user — the same fallback the rest of the app's credentials use.

use serde_json::Value;

const SERVICE: &str = "vivianne";

/// As `keychain_store::offline` in `vivianne-ai`, which this crate may not depend on.
fn offline() -> bool {
    std::env::var_os("VIV_OFFLINE_SIGNINS").is_some()
        || std::env::current_exe()
            .ok()
            .is_some_and(|exe| exe.parent().is_some_and(|dir| dir.ends_with("deps")))
}

fn entry(key: &str) -> Option<keyring::Entry> {
    // A test run never opens the keychain; what it keeps goes to the file in its own home.
    if offline() {
        return None;
    }
    keyring::Entry::new(SERVICE, &format!("conn:{key}")).ok()
}

fn file() -> Option<std::path::PathBuf> {
    crate::host::viv_home()
        .ok()
        .map(|h| h.join("connections.secrets.json"))
}

fn read_file() -> serde_json::Map<String, Value> {
    file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_file(map: &serde_json::Map<String, Value>) -> Result<(), String> {
    let p = file().ok_or("no home folder")?;
    crate::host::write_private(
        &p,
        serde_json::to_string(map)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )
    .map_err(|e| e.to_string())
}

pub async fn get(key: &str) -> Option<Value> {
    let k = key.to_string();
    tokio::task::spawn_blocking(move || match entry(&k).map(|e| e.get_password()) {
        Some(Ok(s)) => serde_json::from_str(&s).ok(),
        Some(Err(keyring::Error::NoEntry)) => read_file().get(&k).cloned(),
        _ => read_file().get(&k).cloned(),
    })
    .await
    .ok()
    .flatten()
}

pub async fn set(key: &str, value: &Value) -> Result<(), String> {
    let (k, json) = (key.to_string(), value.to_string());
    tokio::task::spawn_blocking(move || {
        let why = match entry(&k).map(|e| e.set_password(&json)) {
            Some(Ok(())) => return Ok(()),
            Some(Err(e)) => e.to_string(),
            None => "no keychain entry could be made".to_owned(),
        };
        // Said, not silent: a key that lands in the file instead of the keychain is worth knowing about.
        log::warn!("connections: the keychain refused a secret ({why}); keeping it in an owner-only file instead");
        // An older keychain entry must not outrank the newer file one on the next read.
        if let Some(e) = entry(&k) {
            let _ = e.delete_credential();
        }
        let mut map = read_file();
        map.insert(k, serde_json::from_str(&json).unwrap_or(Value::Null));
        write_file(&map)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Removes a secret from the keychain and the file. An error means it may still be there.
pub async fn delete(key: &str) -> Result<(), String> {
    let k = key.to_string();
    tokio::task::spawn_blocking(move || {
        let mut failed = None;
        if let Some(e) = entry(&k)
            && let Err(err) = e.delete_credential()
            && !matches!(err, keyring::Error::NoEntry)
        {
            failed = Some(err.to_string());
        }
        let mut map = read_file();
        if map.remove(&k).is_some() {
            write_file(&map)?;
        }
        failed.map_or(Ok(()), Err)
    })
    .await
    .map_err(|e| e.to_string())?
}
