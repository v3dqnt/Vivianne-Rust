//! Part of `auth.rs`.

use super::*;

/// Boxed future type for CredentialStore::modify callbacks.
pub type ModifyFuture = std::pin::Pin<Box<dyn std::future::Future<Output = Option<Credential>> + Send>>;

/// App-owned credential storage, keyed by Provider.id.
/// Writes are serialized per provider id so concurrent requests cannot
/// double-refresh a rotated token.
#[async_trait]
pub trait CredentialStore: Send + Sync {
    async fn read(&self, provider_id: &str) -> Result<Option<Credential>, String>;

    /// Serialized read-modify-write — the only write path.
    async fn modify(
        &self,
        provider_id: &str,
        f: Box<dyn FnOnce(Option<Credential>) -> ModifyFuture + Send>,
    ) -> Result<Option<Credential>, String>;

    async fn delete(&self, provider_id: &str) -> Result<(), String>;
}

/// Default in-memory credential store. Writes are serialized per provider.
pub struct InMemoryCredentialStore {
    /// Per-provider async mutex guarding the optional credential.
    locks: Mutex<HashMap<String, Arc<Mutex<Option<Credential>>>>>,
}

impl InMemoryCredentialStore {
    pub fn new() -> Self {
        Self {
            locks: Mutex::new(HashMap::new()),
        }
    }

    async fn get_or_create_lock(&self, provider_id: &str) -> Arc<Mutex<Option<Credential>>> {
        let mut map = self.locks.lock().await;
        map.entry(provider_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(None)))
            .clone()
    }
}

impl Default for InMemoryCredentialStore {
    fn default() -> Self { Self::new() }
}

#[async_trait]
impl CredentialStore for InMemoryCredentialStore {
    async fn read(&self, provider_id: &str) -> Result<Option<Credential>, String> {
        let lock = self.get_or_create_lock(provider_id).await;
        let guard = lock.lock().await;
        Ok(guard.clone())
    }

    async fn modify(
        &self,
        provider_id: &str,
        f: Box<dyn FnOnce(Option<Credential>) -> ModifyFuture + Send>,
    ) -> Result<Option<Credential>, String> {
        let lock = self.get_or_create_lock(provider_id).await;
        let mut guard = lock.lock().await;
        let current = guard.clone();
        let next = f(current.clone()).await;
        if let Some(ref cred) = next {
            *guard = Some(cred.clone());
        }
        Ok(next.or(current))
    }

    async fn delete(&self, provider_id: &str) -> Result<(), String> {
        let lock = self.get_or_create_lock(provider_id).await;
        let mut guard = lock.lock().await;
        *guard = None;
        Ok(())
    }
}

// ============================================================================
// FileBackedCredentialStore — persists credentials to a JSON file
// ============================================================================

/// File-backed credential store. Credentials are stored as a JSON map keyed by provider id.
/// Writes are serialized per-provider (through in-memory Mutex) and the file is updated
/// on every write. Reads are served from an in-memory cache.
pub struct FileBackedCredentialStore {
    path: std::path::PathBuf,
    locks: Mutex<HashMap<String, Arc<Mutex<Option<Credential>>>>>,
    cache: Mutex<HashMap<String, Credential>>,
}

impl FileBackedCredentialStore {
    pub async fn new(path: impl Into<std::path::PathBuf>) -> Result<Self, String> {
        let path = path.into();
        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|e| format!("Failed to create credential dir: {}", e))?;
        }
        let cache = if path.exists() {
            let contents = tokio::fs::read_to_string(&path).await.map_err(|e| format!("Failed to read credentials: {}", e))?;
            if contents.trim().is_empty() {
                HashMap::new()
            } else {
                serde_json::from_str(&contents).map_err(|e| format!("Failed to parse credentials: {}", e))?
            }
        } else {
            HashMap::new()
        };
        Ok(Self {
            path,
            locks: Mutex::new(HashMap::new()),
            cache: Mutex::new(cache),
        })
    }

    async fn get_or_create_lock(&self, provider_id: &str) -> Arc<Mutex<Option<Credential>>> {
        let mut map = self.locks.lock().await;
        map.entry(provider_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(None)))
            .clone()
    }

    async fn persist(&self) -> Result<(), String> {
        let cache = self.cache.lock().await;
        let json = serde_json::to_string_pretty(&*cache).map_err(|e| e.to_string())?;
        // Owner-only from the moment it exists, not chmodded afterwards.
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || crate::paths::write_private(&path, json.as_bytes()))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())
    }
}

#[async_trait]
impl CredentialStore for FileBackedCredentialStore {
    async fn read(&self, provider_id: &str) -> Result<Option<Credential>, String> {
        let lock = self.get_or_create_lock(provider_id).await;
        let _guard = lock.lock().await;
        let cache = self.cache.lock().await;
        Ok(cache.get(provider_id).cloned())
    }

    async fn modify(
        &self,
        provider_id: &str,
        f: Box<dyn FnOnce(Option<Credential>) -> ModifyFuture + Send>,
    ) -> Result<Option<Credential>, String> {
        let lock = self.get_or_create_lock(provider_id).await;
        let _guard = lock.lock().await;
        let current = {
            let cache = self.cache.lock().await;
            cache.get(provider_id).cloned()
        };
        let next = f(current.clone()).await;
        {
            let mut cache = self.cache.lock().await;
            match &next {
                Some(ref cred) => {
                    cache.insert(provider_id.to_string(), (*cred).clone());
                }
                None => {
                    cache.remove(provider_id);
                }
            }
        }
        self.persist().await?;
        Ok(next.or(current))
    }

    async fn delete(&self, provider_id: &str) -> Result<(), String> {
        let lock = self.get_or_create_lock(provider_id).await;
        let _guard = lock.lock().await;
        {
            let mut cache = self.cache.lock().await;
            cache.remove(provider_id);
        }
        self.persist().await?;
        Ok(())
    }
}

// ============================================================================
// ApiKeyResolver (auth/types.ts)
// ============================================================================
