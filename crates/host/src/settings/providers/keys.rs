//! One key per provider, plus extra keys that take over when one is rate limited or out of credit.

use serde::Serialize;
use vivianne_ai::ai::auth::{CredentialStatus, PoolEntryInfo, RotationStrategy};
use vivianne_ai::providers::{Hub, KeySource};

/// The orders extra keys can be taken in, as (strategy, id, label).
pub const STRATEGIES: [(RotationStrategy, &str, &str); 4] = [
    (
        RotationStrategy::FillFirst,
        "fill_first",
        "Use one until it fails",
    ),
    (RotationStrategy::RoundRobin, "round_robin", "Take turns"),
    (
        RotationStrategy::LeastUsed,
        "least_used",
        "Prefer the idlest",
    ),
    (RotationStrategy::Random, "random", "Random"),
];

#[must_use]
pub fn connected(source: Option<KeySource>) -> bool {
    matches!(source, Some(KeySource::Saved | KeySource::Environment))
}

#[must_use]
pub fn source_label(source: Option<KeySource>) -> &'static str {
    match source {
        Some(KeySource::Saved) => "Key saved",
        Some(KeySource::Environment) => "From an environment variable",
        _ => "No key",
    }
}

/// What a key in the pool is doing.
#[must_use]
pub fn status_text(entry: &PoolEntryInfo) -> String {
    if !entry.in_cooldown {
        return if entry.request_count > 0 {
            format!("{} requests", entry.request_count)
        } else {
            "Ready".to_owned()
        };
    }
    match entry.status {
        CredentialStatus::QuotaOrBilling => "Out of credit, cooling down".to_owned(),
        CredentialStatus::Retryable => "Rate limited, cooling down".to_owned(),
        _ => "Failed, cooling down".to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolKey {
    pub id: String,
    pub label: String,
    /// The provider's own key, which is removed with [`delete`] and not from the pool.
    pub primary: bool,
    pub status: String,
    pub cooling: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StrategyChoice {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pool {
    pub keys: Vec<PoolKey>,
    pub strategy: String,
    pub strategies: Vec<StrategyChoice>,
}

#[must_use]
pub fn pool_of(entries: &[PoolEntryInfo], strategy: RotationStrategy) -> Pool {
    Pool {
        keys: entries
            .iter()
            .map(|e| PoolKey {
                id: e.id.clone(),
                label: e.label.clone(),
                primary: e.source == "primary",
                status: status_text(e),
                cooling: e.in_cooldown,
            })
            .collect(),
        strategy: STRATEGIES
            .iter()
            .find(|(s, _, _)| *s == strategy)
            .map_or("fill_first", |(_, id, _)| id)
            .to_owned(),
        strategies: STRATEGIES
            .iter()
            .map(|(_, id, label)| StrategyChoice {
                id: (*id).to_owned(),
                label: (*label).to_owned(),
            })
            .collect(),
    }
}

/// # Errors
/// A word that names no order.
pub fn strategy_from(word: &str) -> Result<RotationStrategy, String> {
    STRATEGIES
        .iter()
        .find(|(_, id, _)| *id == word)
        .map(|(strategy, _, _)| *strategy)
        .ok_or_else(|| format!("There is no key order called {word}."))
}

/// Refuses an id that is no provider's, so nothing is filed under a name nothing reads.
pub(super) fn known(provider: &str) -> Result<(), String> {
    let gateway = provider == "vercel";
    (gateway || vivianne_ai::ai::provider_registry::provider_spec(provider).is_some())
        .then_some(())
        .ok_or_else(|| format!("There is no provider called {provider}."))
}

/// # Errors
/// An unknown provider, an empty key, or a key store that refused.
pub async fn save(hub: &Hub, provider: &str, key: &str) -> Result<(), String> {
    known(provider)?;
    hub.save_key(provider, key).await
}

/// # Errors
/// An unknown provider, or a key store that refused.
pub async fn delete(hub: &Hub, provider: &str) -> Result<(), String> {
    known(provider)?;
    hub.delete_key(provider).await
}

pub async fn pool(hub: &Hub, provider: &str) -> Pool {
    let (entries, strategy) = hub.pool(provider).await;
    pool_of(&entries, strategy)
}

/// # Errors
/// An unknown provider, an empty key, or a key store that refused.
pub async fn add_extra(hub: &Hub, provider: &str, label: &str, key: &str) -> Result<(), String> {
    known(provider)?;
    hub.add_pool_key(provider, label, key).await
}

/// # Errors
/// An unknown provider, or a key store that refused.
pub async fn remove_extra(hub: &Hub, provider: &str, key_id: &str) -> Result<(), String> {
    known(provider)?;
    hub.remove_pool_key(provider, key_id).await
}

/// # Errors
/// An unknown provider or order.
pub async fn set_strategy(hub: &Hub, provider: &str, word: &str) -> Result<(), String> {
    known(provider)?;
    hub.set_strategy(provider, strategy_from(word)?).await;
    Ok(())
}

/// # Errors
/// An unknown provider.
pub async fn reset_cooldowns(hub: &Hub, provider: &str) -> Result<(), String> {
    known(provider)?;
    hub.reset_cooldowns(provider).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(
        source: &str,
        status: CredentialStatus,
        requests: u64,
        cooling: bool,
    ) -> PoolEntryInfo {
        PoolEntryInfo {
            id: "k".into(),
            label: "Main".into(),
            source: source.into(),
            status,
            request_count: requests,
            cooldown_until: None,
            last_used_at: None,
            in_cooldown: cooling,
        }
    }

    #[test]
    fn a_key_says_whether_it_is_ready_used_or_cooling_and_why() {
        use CredentialStatus::{Ok, QuotaOrBilling, Retryable};
        assert_eq!(status_text(&entry("pool", Ok, 0, false)), "Ready");
        assert_eq!(status_text(&entry("pool", Ok, 3, false)), "3 requests");
        assert_eq!(
            status_text(&entry("pool", QuotaOrBilling, 3, true)),
            "Out of credit, cooling down"
        );
        assert_eq!(
            status_text(&entry("pool", Retryable, 3, true)),
            "Rate limited, cooling down"
        );
    }

    #[test]
    fn the_pool_marks_the_main_key_and_names_its_order() {
        let pool = pool_of(
            &[entry("primary", CredentialStatus::Ok, 0, false)],
            RotationStrategy::LeastUsed,
        );
        assert!(pool.keys[0].primary);
        assert_eq!(pool.strategy, "least_used");
        assert_eq!(
            strategy_from("round_robin"),
            Ok(RotationStrategy::RoundRobin)
        );
        assert!(strategy_from("alphabetical").is_err());
    }

    #[test]
    fn only_a_provider_something_reads_can_hold_a_key() {
        assert!(known("anthropic").is_ok());
        assert!(known("nobody").is_err());
    }
}
