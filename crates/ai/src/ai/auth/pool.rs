//! Part of `auth.rs`.

use super::*;

// ── Runtime state store — cooldowns, request counts, rotation strategy ──────

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct RuntimeFile {
    #[serde(default)]
    strategies: HashMap<String, RotationStrategy>,
    /// provider_id -> credential_id -> state
    #[serde(default)]
    state: HashMap<String, HashMap<String, CredentialRuntimeState>>,
}

pub struct PoolRuntimeStore {
    path: std::path::PathBuf,
    inner: Mutex<RuntimeFile>,
}

impl PoolRuntimeStore {
    pub async fn new(path: impl Into<std::path::PathBuf>) -> Self {
        let path = path.into();
        let inner = match tokio::fs::read_to_string(&path).await {
            Ok(contents) if !contents.trim().is_empty() => serde_json::from_str(&contents).unwrap_or_default(),
            _ => RuntimeFile::default(),
        };
        Self { path, inner: Mutex::new(inner) }
    }

    async fn persist(&self, file: &RuntimeFile) {
        if let Some(parent) = self.path.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        if let Ok(json) = serde_json::to_string_pretty(file) {
            let _ = tokio::fs::write(&self.path, json).await;
        }
    }

    pub async fn strategy(&self, provider_id: &str) -> RotationStrategy {
        self.inner.lock().await.strategies.get(provider_id).copied().unwrap_or_default()
    }

    pub async fn set_strategy(&self, provider_id: &str, strategy: RotationStrategy) {
        let mut file = self.inner.lock().await;
        file.strategies.insert(provider_id.to_string(), strategy);
        self.persist(&file).await;
    }

    pub async fn state_of(&self, provider_id: &str, credential_id: &str) -> CredentialRuntimeState {
        self.inner.lock().await.state.get(provider_id).and_then(|m| m.get(credential_id)).cloned().unwrap_or_default()
    }

    pub async fn mark_result(&self, provider_id: &str, credential_id: &str, status: CredentialStatus) {
        let mut file = self.inner.lock().await;
        let entry = file.state.entry(provider_id.to_string()).or_default().entry(credential_id.to_string()).or_default();
        entry.request_count += 1;
        entry.last_used_at = Some(now_ms());
        entry.last_status = status;
        entry.cooldown_until = cooldown_for(status).map(|d| now_ms() + d);
        self.persist(&file).await;
    }

    pub async fn reset_cooldowns(&self, provider_id: &str) {
        let mut file = self.inner.lock().await;
        if let Some(states) = file.state.get_mut(provider_id) {
            for s in states.values_mut() {
                s.cooldown_until = None;
            }
        }
        self.persist(&file).await;
    }

    /// Remove any leftover runtime state for a deleted credential — doesn't
    /// error if there was none (removing a key that never failed).
    pub async fn forget(&self, provider_id: &str, credential_id: &str) {
        let mut file = self.inner.lock().await;
        if let Some(states) = file.state.get_mut(provider_id) {
            states.remove(credential_id);
        }
        self.persist(&file).await;
    }
}

// ── The pool facade ──────────────────────────────────────────────────────────

pub struct CredentialPool {
    pub secrets: Arc<dyn PoolSecretsStore>,
    pub runtime: Arc<PoolRuntimeStore>,
}

impl CredentialPool {
    /// Resolve the ordered, cooldown-filtered candidate list for a provider.
    /// `primary` is the existing single "primary" key (label, api_key), if
    /// any — resolved by the caller via the pre-existing `resolve_api_key`
    /// path, since that already knows about env-var fallback, the
    /// nvidia/nvidia-nim sibling alias, and the "local" dummy-key case.
    pub async fn candidates(&self, provider_id: &str, primary: Option<(String, String)>) -> Vec<PoolCandidate> {
        let mut all: Vec<(PoolCandidate, CredentialRuntimeState)> = Vec::new();

        if let Some((label, api_key)) = primary {
            let state = self.runtime.state_of(provider_id, "primary").await;
            all.push((PoolCandidate { id: "primary".to_string(), label, api_key }, state));
        }

        for cred in self.secrets.list(provider_id).await.unwrap_or_default() {
            let state = self.runtime.state_of(provider_id, &cred.id).await;
            all.push((PoolCandidate { id: cred.id, label: cred.label, api_key: cred.api_key }, state));
        }

        let now = now_ms();
        all.retain(|(_, state)| !matches!(state.cooldown_until, Some(t) if t > now));

        match self.runtime.strategy(provider_id).await {
            RotationStrategy::FillFirst => {}
            RotationStrategy::RoundRobin => {
                all.sort_by_key(|(_, s)| s.last_used_at.unwrap_or(0));
            }
            RotationStrategy::LeastUsed => {
                all.sort_by_key(|(_, s)| s.request_count);
            }
            RotationStrategy::Random => {
                all.shuffle(&mut rand::rng());
            }
        }

        all.into_iter().map(|(c, _)| c).collect()
    }

    pub async fn mark_result(&self, provider_id: &str, credential_id: &str, status: CredentialStatus) {
        self.runtime.mark_result(provider_id, credential_id, status).await;
    }

    /// Full listing for the Settings UI, including the primary key (if any)
    /// as a synthetic first entry.
    pub async fn list_for_ui(&self, provider_id: &str, primary_label: Option<String>) -> Vec<PoolEntryInfo> {
        let now = now_ms();
        let mut out = Vec::new();

        if let Some(label) = primary_label {
            let state = self.runtime.state_of(provider_id, "primary").await;
            out.push(PoolEntryInfo {
                id: "primary".to_string(),
                label,
                source: "primary".to_string(),
                status: state.last_status,
                request_count: state.request_count,
                cooldown_until: state.cooldown_until,
                last_used_at: state.last_used_at,
                in_cooldown: matches!(state.cooldown_until, Some(t) if t > now),
            });
        }

        for cred in self.secrets.list(provider_id).await.unwrap_or_default() {
            let state = self.runtime.state_of(provider_id, &cred.id).await;
            out.push(PoolEntryInfo {
                id: cred.id,
                label: cred.label,
                source: "pool".to_string(),
                status: state.last_status,
                request_count: state.request_count,
                cooldown_until: state.cooldown_until,
                last_used_at: state.last_used_at,
                in_cooldown: matches!(state.cooldown_until, Some(t) if t > now),
            });
        }

        out
    }
}
