//! Part of `lib.rs`.

use super::{
    MemoryEntry, USER_ROOT, append_entry, defense, hindsight, now_ms, read_state, shape, sleep,
    slug, spawn_background_dedup, store, trace, writes,
};

pub(super) fn format_entries(entries: &[MemoryEntry]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    entries
        .iter()
        .map(|e| format!("- [{}] {}", e.kind, e.text.trim()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A plain note: a project fact, as the older callers and tests write one.
pub async fn remember(
    root: &str,
    text: &str,
    key: Option<String>,
    auth: Option<std::sync::Arc<vivianne_ai::ai::auth::AuthState>>,
) -> Result<MemoryEntry, String> {
    let write = shape::Write {
        kind: shape::Kind::Fact,
        scope: shape::Scope::Project,
        text: text.trim().to_owned(),
        why: None,
        key,
        evidence: None,
    };
    remember_write(root, &write, auth).await
}

/// Saves a write that passed `shape::parse`, into the user's own store or this project's by its scope.
pub async fn remember_write(
    project: &str,
    write: &shape::Write,
    auth: Option<std::sync::Arc<vivianne_ai::ai::auth::AuthState>>,
) -> Result<MemoryEntry, String> {
    let root = match write.scope {
        shape::Scope::User => USER_ROOT,
        shape::Scope::Project => project,
    };
    let text = write.stored_text();
    let text = text.as_str();
    let key = write.key.clone();
    let kind = write.kind.as_str();
    if text.trim().is_empty() {
        return Err("text must not be empty".to_string());
    }
    // Memory defense: secrets and card numbers are hidden (or the memory refused), and counted.
    let state = read_state(project).await;
    let policy = if state.block_secrets {
        defense::Policy::Block
    } else {
        defense::Policy::Redact
    };
    let screened = match defense::screen(text.trim(), policy) {
        Some(s) => s,
        None => {
            let found = defense::apply_redaction(text.trim()).count as u64;
            let _ = writes::update_state(root, |s| s.redacted_count += found).await;
            self::trace::event("remember refused", "it held a secret or a card number");
            return Err("That text holds a secret or a card number, so it was not saved (memory defense is set to refuse these).".to_string());
        }
    };
    let hidden = screened.count as u64;
    let text = screened.text;
    // Saving under a name the caller chose closes what was saved under it before.
    let replaced: Vec<String> = match &key {
        Some(key) => self::store::recent_by_kind(root, kind, 200)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.key == *key)
            .map(|e| e.id)
            .collect(),
        None => Vec::new(),
    };
    let entry = MemoryEntry {
        id: uuid::Uuid::new_v4().to_string(),
        key: key.unwrap_or_else(|| slug(&text)),
        text,
        kind: kind.to_string(),
        session_id: None,
        created_at: now_ms(),
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    };
    // Write first, reconcile later: the near-duplicate check needs a full
    // embed round-trip and no agent turn should sit waiting on it (it used
    // to add seconds between "the model said a fact worth keeping" and its
    // next streamed token). The background task below merges any duplicate
    // into the older entry after the fact. A crash mid-task leaves a
    // duplicate pair, never a lost fact.
    append_entry(root, &entry).await?;
    let _ = self::store::insert_entry(root, &entry).await;
    for old in &replaced {
        let _ = self::store::invalidate_entry(root, old, entry.created_at).await;
    }
    if !replaced.is_empty() {
        writes::retain_entries(root, |e| !replaced.contains(&e.id)).await?;
    }
    self::trace::event(
        "remember",
        &format!(
            "[{} {}, {} hidden] {}",
            write.scope.name(),
            kind,
            hidden,
            entry.text
        ),
    );
    spawn_background_dedup(root, &entry, auth);
    self::sleep::mark_dirty(root);
    writes::update_state(root, |s| {
        s.redacted_count += hidden;
        s.updated_at = now_ms();
    })
    .await?;
    // To a Hindsight server, when one is connected and sending is switched on (redacted again there).
    let mirrored = entry.text.clone();
    tokio::spawn(async move { self::hindsight::retain(&mirrored).await });
    Ok(entry)
}

/// Remove entries whose key or text contains `query` (case-insensitive). Returns removed count.
pub async fn forget(root: &str, query: &str) -> Result<usize, String> {
    let q = query.to_lowercase();
    if q.trim().is_empty() {
        return Err("query must not be empty".to_string());
    }
    let removed = writes::retain_entries(root, |e| {
        !(e.text.to_lowercase().contains(&q) || e.key.to_lowercase().contains(&q))
    })
    .await?;
    let stored = self::store::delete_matching(root, &q).await.unwrap_or(0);
    writes::update_state(root, |s| s.updated_at = now_ms()).await?;
    Ok(removed.max(stored))
}
