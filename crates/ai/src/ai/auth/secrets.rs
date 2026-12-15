//! Part of `auth.rs`.

use super::*;

// ── Secrets store — the actual extra API keys ───────────────────────────────

#[async_trait]
pub trait PoolSecretsStore: Send + Sync {
    async fn list(&self, provider_id: &str) -> Result<Vec<PooledCredential>, String>;
    async fn add(&self, provider_id: &str, label: String, api_key: String) -> Result<PooledCredential, String>;
    async fn remove(&self, provider_id: &str, credential_id: &str) -> Result<(), String>;
}

/// OS keychain backend — one entry per provider (`pool:<provider_id>`),
/// storing the whole `Vec<PooledCredential>` as one JSON blob. Same
/// synchronous-`keyring`-in-`spawn_blocking` pattern as
/// `keychain_store::KeychainCredentialStore`.
pub struct KeychainPoolSecrets {
    locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl Default for KeychainPoolSecrets {
    fn default() -> Self {
        Self::new()
    }
}

impl KeychainPoolSecrets {
    pub fn new() -> Self {
        Self { locks: Mutex::new(HashMap::new()) }
    }

    async fn get_or_create_lock(&self, provider_id: &str) -> Arc<Mutex<()>> {
        let mut map = self.locks.lock().await;
        map.entry(provider_id.to_string()).or_insert_with(|| Arc::new(Mutex::new(()))).clone()
    }

    fn entry_name(provider_id: &str) -> String {
        format!("pool:{provider_id}")
    }

    fn read_sync(provider_id: &str) -> Result<Vec<PooledCredential>, String> {
        let entry = keyring::Entry::new("vivianne", &Self::entry_name(provider_id)).map_err(|e| format!("keyring entry error: {e}"))?;
        match entry.get_password() {
            Ok(json) => serde_json::from_str(&json).map_err(|e| format!("failed to parse stored key pool: {e}")),
            Err(keyring::Error::NoEntry) => Ok(Vec::new()),
            Err(e) => Err(format!("keyring read error: {e}")),
        }
    }

    fn write_sync(provider_id: &str, entries: &[PooledCredential]) -> Result<(), String> {
        let entry = keyring::Entry::new("vivianne", &Self::entry_name(provider_id)).map_err(|e| format!("keyring entry error: {e}"))?;
        if entries.is_empty() {
            return match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(format!("keyring delete error: {e}")),
            };
        }
        let json = serde_json::to_string(entries).map_err(|e| format!("failed to serialize key pool: {e}"))?;
        entry.set_password(&json).map_err(|e| format!("keyring write error: {e}"))
    }
}

#[async_trait]
impl PoolSecretsStore for KeychainPoolSecrets {
    async fn list(&self, provider_id: &str) -> Result<Vec<PooledCredential>, String> {
        let provider_id = provider_id.to_string();
        tokio::task::spawn_blocking(move || Self::read_sync(&provider_id)).await.map_err(|e| format!("keyring task panicked: {e}"))?
    }

    async fn add(&self, provider_id: &str, label: String, api_key: String) -> Result<PooledCredential, String> {
        let lock = self.get_or_create_lock(provider_id).await;
        let _guard = lock.lock().await;
        let mut entries = self.list(provider_id).await?;
        let entry = PooledCredential {
            id: uuid_like_id(),
            label,
            api_key,
            added_at: now_ms(),
        };
        entries.push(entry.clone());
        let provider_id_owned = provider_id.to_string();
        tokio::task::spawn_blocking(move || Self::write_sync(&provider_id_owned, &entries))
            .await
            .map_err(|e| format!("keyring task panicked: {e}"))??;
        Ok(entry)
    }

    async fn remove(&self, provider_id: &str, credential_id: &str) -> Result<(), String> {
        let lock = self.get_or_create_lock(provider_id).await;
        let _guard = lock.lock().await;
        let mut entries = self.list(provider_id).await?;
        entries.retain(|e| e.id != credential_id);
        let provider_id_owned = provider_id.to_string();
        tokio::task::spawn_blocking(move || Self::write_sync(&provider_id_owned, &entries))
            .await
            .map_err(|e| format!("keyring task panicked: {e}"))??;
        Ok(())
    }
}

/// Plaintext file fallback — mirrors `auth::FileBackedCredentialStore`,
/// used only when the OS keychain isn't reachable (same condition
/// `AuthState` already checks in `lib.rs`).
pub struct FilePoolSecrets {
    path: std::path::PathBuf,
    cache: Mutex<HashMap<String, Vec<PooledCredential>>>,
}

impl FilePoolSecrets {
    pub async fn new(path: impl Into<std::path::PathBuf>) -> Result<Self, String> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|e| format!("failed to create pool secrets dir: {e}"))?;
        }
        let cache = if path.exists() {
            let contents = tokio::fs::read_to_string(&path).await.map_err(|e| format!("failed to read pool secrets: {e}"))?;
            if contents.trim().is_empty() { HashMap::new() } else { serde_json::from_str(&contents).map_err(|e| format!("failed to parse pool secrets: {e}"))? }
        } else {
            HashMap::new()
        };
        Ok(Self { path, cache: Mutex::new(cache) })
    }

    async fn persist(&self, cache: &HashMap<String, Vec<PooledCredential>>) -> Result<(), String> {
        let json = serde_json::to_string_pretty(cache).map_err(|e| e.to_string())?;
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || crate::paths::write_private(&path, json.as_bytes()))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())
    }
}

#[async_trait]
impl PoolSecretsStore for FilePoolSecrets {
    async fn list(&self, provider_id: &str) -> Result<Vec<PooledCredential>, String> {
        let cache = self.cache.lock().await;
        Ok(cache.get(provider_id).cloned().unwrap_or_default())
    }

    async fn add(&self, provider_id: &str, label: String, api_key: String) -> Result<PooledCredential, String> {
        let mut cache = self.cache.lock().await;
        let entry = PooledCredential { id: uuid_like_id(), label, api_key, added_at: now_ms() };
        cache.entry(provider_id.to_string()).or_default().push(entry.clone());
        self.persist(&cache).await?;
        Ok(entry)
    }

    async fn remove(&self, provider_id: &str, credential_id: &str) -> Result<(), String> {
        let mut cache = self.cache.lock().await;
        if let Some(list) = cache.get_mut(provider_id) {
            list.retain(|e| e.id != credential_id);
        }
        self.persist(&cache).await?;
        Ok(())
    }
}

/// Last-resort in-memory fallback if even the temp-dir file store can't be
/// created — matches `InMemoryCredentialStore`'s role for `AuthState` above.
/// Extra pool keys just won't survive a restart; better than failing app
/// startup over a secondary feature.
#[derive(Default)]
pub struct InMemoryPoolSecrets {
    entries: Mutex<HashMap<String, Vec<PooledCredential>>>,
}

impl InMemoryPoolSecrets {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl PoolSecretsStore for InMemoryPoolSecrets {
    async fn list(&self, provider_id: &str) -> Result<Vec<PooledCredential>, String> {
        Ok(self.entries.lock().await.get(provider_id).cloned().unwrap_or_default())
    }

    async fn add(&self, provider_id: &str, label: String, api_key: String) -> Result<PooledCredential, String> {
        let entry = PooledCredential { id: uuid_like_id(), label, api_key, added_at: now_ms() };
        self.entries.lock().await.entry(provider_id.to_string()).or_default().push(entry.clone());
        Ok(entry)
    }

    async fn remove(&self, provider_id: &str, credential_id: &str) -> Result<(), String> {
        if let Some(list) = self.entries.lock().await.get_mut(provider_id) {
            list.retain(|e| e.id != credential_id);
        }
        Ok(())
    }
}

pub(super) fn uuid_like_id() -> String {
    // No uuid crate dependency needed for an internal, non-cryptographic id —
    // timestamp + a random suffix is unique enough for "one user's local pool."
    use rand::Rng;
    format!("{:x}-{:x}", now_ms(), rand::rng().random::<u32>())
}
