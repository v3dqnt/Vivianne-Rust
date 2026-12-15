//! Auth module — translated from `packages/ai/src/auth/`
//!
//! Covers: types, credential-store, resolve, helpers and context.

use crate::events::Events;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use crate::ai::utils::now_ms;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;

// ── Re-exports ─────────────────────────────────────────────────────────────

pub type ProviderEnv = HashMap<String, String>;
pub type ProviderHeaders = HashMap<String, String>;

// ============================================================================
// Types (auth/types.ts)
// ============================================================================

/// Request auth for a single model request.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelAuth {
    pub api_key: Option<String>,
    pub headers: Option<ProviderHeaders>,
    pub base_url: Option<String>,
}

fn default_api_key_type() -> String {
    "api_key".to_string()
}

fn default_oauth_type() -> String {
    "oauth".to_string()
}

/// Stored API-key credential.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyCredential {
    #[serde(rename = "type", skip_serializing, default = "default_api_key_type")]
    pub kind: String, // always "api_key"
    pub key: Option<String>,
    pub env: Option<ProviderEnv>,
}

/// Stored OAuth credential.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthCredential {
    #[serde(rename = "type", skip_serializing, default = "default_oauth_type")]
    pub kind: String, // always "oauth"
    pub access_token: String,
    pub refresh_token: Option<String>,
    /// Expiry as Unix millis.
    pub expires: u64,
}

/// One type-tagged credential per provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Credential {
    ApiKey(ApiKeyCredential),
    OAuth(OAuthCredential),
}

impl Credential {
    pub fn as_api_key(&self) -> Option<&ApiKeyCredential> {
        if let Credential::ApiKey(ref k) = self { Some(k) } else { None }
    }
    pub fn as_oauth(&self) -> Option<&OAuthCredential> {
        if let Credential::OAuth(ref o) = self { Some(o) } else { None }
    }
}

/// Result of resolving auth for a model.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResult {
    pub auth: ModelAuth,
    /// Provider-scoped env/config values resolved from credentials.
    pub env: Option<ProviderEnv>,
    /// Human-readable label for status UI.
    pub source: Option<String>,
}

// ============================================================================
// Error types
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelsErrorCode {
    ModelSource,
    ModelValidation,
    Provider,
    Stream,
    Auth,
    Oauth,
}

#[derive(Debug, Clone)]
pub struct ModelsError {
    pub code: ModelsErrorCode,
    pub message: String,
    pub cause: Option<String>,
}

impl ModelsError {
    pub fn new(code: ModelsErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            cause: None,
        }
    }
}

impl std::fmt::Display for ModelsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{:?}] {}", self.code, self.message)
    }
}

impl std::error::Error for ModelsError {}

/// Convenience type alias for auth results.
pub type AuthResultOk = Result<Option<AuthResult>, ModelsError>;

// ============================================================================
// AuthContext (auth/context.ts)
// ============================================================================

/// Environment access for auth resolution. Injectable for tests.
#[async_trait]
pub trait AuthContext: Send + Sync {
    async fn env(&self, name: &str) -> Option<String>;
    /// Check whether a file exists. Supports leading `~`.
    async fn file_exists(&self, path: &str) -> bool;
}

/// Default auth context: env vars from process env, file existence via std::fs.
pub struct DefaultAuthContext;

#[async_trait]
impl AuthContext for DefaultAuthContext {
    async fn env(&self, name: &str) -> Option<String> {
        let val = std::env::var(name).ok()?;
        if val.trim().is_empty() {
            None
        } else {
            Some(val)
        }
    }

    async fn file_exists(&self, path: &str) -> bool {
        let resolved = if let Some(rest) = path.strip_prefix('~') {
            match dirs::home_dir() {
                Some(home) => format!("{}{}", home.to_string_lossy(), rest),
                None => return false,
            }
        } else {
            path.to_string()
        };
        Path::new(&resolved).exists()
    }
}

/// Auth context that overlays provider env overrides on top of a base context.
pub struct OverlayAuthContext<'a> {
    pub base: &'a (dyn AuthContext + Send + Sync),
    pub overlay: &'a ProviderEnv,
}

#[async_trait]
impl<'a> AuthContext for OverlayAuthContext<'a> {
    async fn env(&self, name: &str) -> Option<String> {
        if let Some(val) = self.overlay.get(name) {
            if !val.trim().is_empty() {
                return Some(val.clone());
            }
        }
        self.base.env(name).await
    }

    async fn file_exists(&self, path: &str) -> bool {
        self.base.file_exists(path).await
    }
}

// ============================================================================
// CredentialStore (auth/credential-store.ts)
// ============================================================================

#[async_trait]
pub trait ApiKeyResolver: Send + Sync {
    fn name(&self) -> &str;
    async fn resolve(
        &self,
        ctx: &dyn AuthContext,
        credential: Option<&ApiKeyCredential>,
    ) -> Result<Option<AuthResult>, ModelsError>;
}

// ============================================================================
// Helpers (auth/helpers.ts)
// ============================================================================

/// Standard env-var API-key resolver. Stored key wins, then first set env var.
pub struct EnvApiKeyAuth {
    pub name: String,
    pub env_vars: Vec<String>,
}

impl EnvApiKeyAuth {
    pub fn new(name: impl Into<String>, env_vars: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            name: name.into(),
            env_vars: env_vars.into_iter().map(|s| s.into()).collect(),
        }
    }
}

#[async_trait]
impl ApiKeyResolver for EnvApiKeyAuth {
    fn name(&self) -> &str {
        &self.name
    }

    async fn resolve(
        &self,
        ctx: &dyn AuthContext,
        credential: Option<&ApiKeyCredential>,
    ) -> Result<Option<AuthResult>, ModelsError> {
        // Stored key wins
        if let Some(cred) = credential {
            if let Some(ref key) = cred.key {
                if !key.trim().is_empty() {
                    return Ok(Some(AuthResult {
                        auth: ModelAuth {
                            api_key: Some(key.clone()),
                            ..Default::default()
                        },
                        env: cred.env.clone(),
                        source: Some("stored credential".to_string()),
                    }));
                }
            }
        }
        // Fall through to env vars
        for env_var in &self.env_vars {
            if let Some(value) = ctx.env(env_var).await {
                return Ok(Some(AuthResult {
                    auth: ModelAuth {
                        api_key: Some(value),
                        ..Default::default()
                    },
                    env: credential.and_then(|c| c.env.clone()),
                    source: Some(env_var.clone()),
                }));
            }
        }
        Ok(None)
    }
}

// ============================================================================
// Tauri commands
// ============================================================================

/// Shared auth state for Tauri.
pub struct AuthState {
    pub store: Arc<dyn CredentialStore>,
    pub auth_context: Arc<dyn AuthContext>,
}

impl AuthState {
    /// Create an in-memory auth state.
    pub fn new() -> Self {
        Self {
            store: Arc::new(InMemoryCredentialStore::new()),
            auth_context: Arc::new(DefaultAuthContext),
        }
    }

    /// Create a file-backed auth state.
    pub async fn with_file_store(path: impl Into<std::path::PathBuf>) -> Result<Self, String> {
        let store = FileBackedCredentialStore::new(path).await?;
        Ok(Self {
            store: Arc::new(store),
            auth_context: Arc::new(DefaultAuthContext),
        })
    }

    /// Create an OS-keychain-backed auth state — API keys never touch disk
    /// in plaintext. See `keychain_store::KeychainCredentialStore`.
    pub fn with_keychain_store() -> Self {
        Self {
            store: Arc::new(super::keychain_store::KeychainCredentialStore::new()),
            auth_context: Arc::new(DefaultAuthContext),
        }
    }
}

impl Default for AuthState {
    fn default() -> Self { Self::new() }
}

impl std::fmt::Debug for AuthState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthState")
            .field("store", &"<dyn CredentialStore>")
            .field("auth_context", &"<dyn AuthContext>")
            .finish()
    }
}

// ============================================================================
// Credential pools — same-provider key rotation (formerly credential_pool.rs,
// merged in here since "the primary key" above and "extra pool keys" below
// are the same underlying concept — one provider, a list of usable keys —
// artificially split across two files/modules). Ported from Hermes Agent's
// `credential_pool.py`/`runtime_provider.py` design: a second working key
// for the same provider is tried before ever falling back to a *different*
// provider, since that's usually all a rate limit or an exhausted trial key
// actually needs.
//
// Two independent stores, deliberately: the single "primary" key above
// (OS keychain or file, via `AuthState`) is untouched by this section — a
// user who never adds a second key sees zero behavior change. *Additional*
// pool keys go through their own secrets store (same keychain-or-file
// backend selection as `AuthState`, so the security posture matches).
// Runtime state (cooldowns, request counts, rotation strategy) is never
// sensitive, so it always lives in one small JSON file regardless of which
// secrets backend is active — no reason to put counters behind the OS
// keychain.
// ============================================================================

use rand::seq::SliceRandom;

mod store;
pub use store::*;
mod secrets;
pub use secrets::*;
mod pool;
pub use pool::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RotationStrategy {
    /// Keep using the first healthy candidate until it cools down, then
    /// move to the next. The default — matches "just add a backup key."
    #[default]
    FillFirst,
    /// Prefer whichever candidate was used longest ago.
    RoundRobin,
    /// Prefer whichever candidate has the lowest total request count.
    LeastUsed,
    /// Shuffle the healthy candidates each time.
    Random,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialStatus {
    #[default]
    Ok,
    /// Looked like a transient/provider-wide error (rate limit, 5xx).
    Retryable,
    /// Looked like this key specifically is out of quota/billing.
    QuotaOrBilling,
    /// Failed in a way that didn't match a known shape (bad/revoked key, etc).
    Other,
}

impl From<super::utils::CredentialErrorClass> for CredentialStatus {
    fn from(class: super::utils::CredentialErrorClass) -> Self {
        match class {
            super::utils::CredentialErrorClass::Retryable => CredentialStatus::Retryable,
            super::utils::CredentialErrorClass::QuotaOrBilling => CredentialStatus::QuotaOrBilling,
            super::utils::CredentialErrorClass::Other => CredentialStatus::Other,
        }
    }
}

/// One extra key in a provider's pool. The primary key (from `AuthState`)
/// is never represented as one of these — it's folded in synthetically at
/// read time, see `CredentialPool::candidates`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PooledCredential {
    pub id: String,
    pub label: String,
    pub api_key: String,
    pub added_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialRuntimeState {
    pub request_count: u64,
    pub cooldown_until: Option<u64>,
    pub last_used_at: Option<u64>,
    pub last_status: CredentialStatus,
}

/// A ready-to-use candidate, resolved and ordered — what `loop_core.rs`
/// actually consumes. Never includes cooling-down entries.
#[derive(Debug, Clone)]
pub struct PoolCandidate {
    pub id: String,
    pub label: String,
    pub api_key: String,
}

/// Read-only view for the Settings UI — never carries the raw key.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolEntryInfo {
    pub id: String,
    pub label: String,
    /// "primary" (the existing single-key slot) or "pool" (added here).
    pub source: String,
    pub status: CredentialStatus,
    pub request_count: u64,
    pub cooldown_until: Option<u64>,
    pub last_used_at: Option<u64>,
    pub in_cooldown: bool,
}

const RATE_LIMIT_COOLDOWN_MS: u64 = 60 * 60 * 1000; // 1h — matches Hermes' 429 cooldown
const QUOTA_COOLDOWN_MS: u64 = 24 * 60 * 60 * 1000; // 24h — matches Hermes' 402 cooldown
const OTHER_COOLDOWN_MS: u64 = 60 * 60 * 1000; // 1h — unclassified failure, be conservative but not as harsh as a confirmed quota error

fn cooldown_for(status: CredentialStatus) -> Option<u64> {
    match status {
        CredentialStatus::Ok => None,
        CredentialStatus::Retryable => Some(RATE_LIMIT_COOLDOWN_MS),
        CredentialStatus::QuotaOrBilling => Some(QUOTA_COOLDOWN_MS),
        CredentialStatus::Other => Some(OTHER_COOLDOWN_MS),
    }
}

/// The app's `AuthState`, waiting for startup to register it if necessary.
///
/// `setup` registers `AuthState` only after probing the OS keychain — a real
/// blocking syscall — but Tauri creates the configured windows before `setup`
/// finishes, so the frontend's first commands can arrive while the probe is
/// still running. `app.state()` panics on unregistered state, which is what
/// happened: `cmd_list_skills` and `cmd_debug_agent_status` both run at launch,
/// and a panic there left the skills list empty until the next reload.
///
/// Waiting is the right answer rather than erroring: the state is guaranteed
/// to arrive, and only a caller that races startup ever waits at all. The
/// bound turns a genuinely broken startup back into the loud failure it was.
static GLOBAL_STATE: std::sync::OnceLock<Arc<AuthState>> = std::sync::OnceLock::new();

/// Register the app's credential store for code that has no `Events`.
pub fn set_global(state: Arc<AuthState>) {
    let _ = GLOBAL_STATE.set(state);
}

/// The app's credential store, once startup has registered it.
pub fn global() -> Option<Arc<AuthState>> {
    GLOBAL_STATE.get().cloned()
}

/// A stored API key for `provider`, if the app has one.
pub async fn stored_api_key(provider: &str) -> Option<String> {
    let state = global()?;
    match state.store.read(provider).await.ok().flatten()? {
        Credential::ApiKey(k) => k.key.filter(|k| !k.trim().is_empty()),
        Credential::OAuth(o) => Some(o.access_token),
    }
}

pub async fn wait_for_state(app: &Events) -> Arc<AuthState> {
    const POLL: std::time::Duration = std::time::Duration::from_millis(25);
    const LIMIT: u32 = 600; // 15 s
    for _ in 0..LIMIT {
        if let Some(state) = app.try_state::<Arc<AuthState>>() {
            return (*state).clone();
        }
        tokio::time::sleep(POLL).await;
    }
    panic!("AuthState was still not registered 15s after startup — setup failed before app.manage(auth_state)");
}

// ── Tauri commands (credential pool) ─────────────────────────────────────────

#[cfg(test)]
mod pool_tests {
    use super::*;

    async fn test_pool() -> CredentialPool {
        let runtime_path = std::env::temp_dir().join(format!("viv_pool_test_{}.json", uuid_like_id()));
        CredentialPool {
            secrets: Arc::new(InMemoryPoolSecrets::new()),
            runtime: Arc::new(PoolRuntimeStore::new(runtime_path).await),
        }
    }

    #[tokio::test]
    async fn single_primary_key_is_the_only_candidate() {
        let pool = test_pool().await;
        let candidates = pool.candidates("openai", Some(("Primary key".to_string(), "sk-abc".to_string()))).await;
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].id, "primary");
        assert_eq!(candidates[0].api_key, "sk-abc");
    }

    #[tokio::test]
    async fn no_primary_and_no_pool_keys_yields_no_candidates() {
        let pool = test_pool().await;
        let candidates = pool.candidates("openai", None).await;
        assert!(candidates.is_empty());
    }

    #[tokio::test]
    async fn fill_first_keeps_primary_before_pool_keys() {
        let pool = test_pool().await;
        pool.secrets.add("openai", "Backup".to_string(), "sk-backup".to_string()).await.unwrap();
        let candidates = pool.candidates("openai", Some(("Primary key".to_string(), "sk-primary".to_string()))).await;
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].id, "primary");
        assert_eq!(candidates[1].label, "Backup");
    }

    #[tokio::test]
    async fn a_cooling_down_key_is_excluded_from_candidates() {
        let pool = test_pool().await;
        let cred = pool.secrets.add("openai", "Backup".to_string(), "sk-backup".to_string()).await.unwrap();
        pool.mark_result("openai", &cred.id, CredentialStatus::QuotaOrBilling).await;

        let candidates = pool.candidates("openai", Some(("Primary key".to_string(), "sk-primary".to_string()))).await;
        assert_eq!(candidates.len(), 1, "the quota-exceeded key must be filtered out while cooling down");
        assert_eq!(candidates[0].id, "primary");
    }

    #[tokio::test]
    async fn a_successful_result_clears_a_prior_cooldown() {
        let pool = test_pool().await;
        let cred = pool.secrets.add("openai", "Backup".to_string(), "sk-backup".to_string()).await.unwrap();
        pool.mark_result("openai", &cred.id, CredentialStatus::Retryable).await;
        assert_eq!(pool.candidates("openai", None).await.len(), 0, "rate-limited key should be cooling down");

        pool.mark_result("openai", &cred.id, CredentialStatus::Ok).await;
        let candidates = pool.candidates("openai", None).await;
        assert_eq!(candidates.len(), 1, "a subsequent Ok result must clear the cooldown");
    }

    #[tokio::test]
    async fn least_used_strategy_orders_by_request_count() {
        let pool = test_pool().await;
        pool.runtime.set_strategy("openai", RotationStrategy::LeastUsed).await;
        let heavily_used = pool.secrets.add("openai", "Heavily used".to_string(), "sk-1".to_string()).await.unwrap();
        let barely_used = pool.secrets.add("openai", "Barely used".to_string(), "sk-2".to_string()).await.unwrap();

        for _ in 0..5 {
            pool.mark_result("openai", &heavily_used.id, CredentialStatus::Ok).await;
        }
        pool.mark_result("openai", &barely_used.id, CredentialStatus::Ok).await;

        let candidates = pool.candidates("openai", None).await;
        assert_eq!(candidates[0].label, "Barely used", "the less-used key should sort first");
    }

    #[test]
    fn cooldown_duration_matches_error_severity() {
        assert_eq!(cooldown_for(CredentialStatus::Ok), None);
        assert_eq!(cooldown_for(CredentialStatus::Retryable), Some(RATE_LIMIT_COOLDOWN_MS));
        assert_eq!(cooldown_for(CredentialStatus::QuotaOrBilling), Some(QUOTA_COOLDOWN_MS));
        assert_eq!(cooldown_for(CredentialStatus::Other), Some(OTHER_COOLDOWN_MS));
    }
}
