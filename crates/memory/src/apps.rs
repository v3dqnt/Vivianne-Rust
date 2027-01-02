//! What micro-apps keep in a project's memory (the app API's `memory.write` and `memory.search`).
//!
//! An app's note is stored as kind `app`, marked with the app's id, in the project's store only (never the person's
//! own). The standing block in every prompt carries only `instruction` and `fact`, so an app's words reach the agent
//! only when recall finds them for a request, marked as the app's: an app cannot write standing orders (R4.3).

use crate::{MemoryEntry, defense, now_ms, slug};

/// The kind app notes are stored under.
pub const KIND: &str = "app";

/// Saves `text` from app `app` in project `root`. Secrets are screened as for any memory.
pub async fn remember(root: &str, app: &str, text: &str) -> Result<(), String> {
    let state = crate::read_state(root).await;
    if !state.enabled {
        return Err("memory is off for this project".to_owned());
    }
    let policy = if state.block_secrets {
        defense::Policy::Block
    } else {
        defense::Policy::Redact
    };
    let screened = defense::screen(text.trim(), policy)
        .ok_or("that text holds a secret or a card number, so it was not saved")?;
    let text = format!("[noted by the micro-app {app}] {}", screened.text);
    let entry = MemoryEntry {
        id: uuid::Uuid::new_v4().to_string(),
        key: slug(&text),
        text,
        kind: KIND.to_owned(),
        session_id: None,
        created_at: now_ms(),
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    };
    crate::append_entry(root, &entry).await?;
    let _ = crate::store::insert_entry(root, &entry).await;
    crate::sleep::mark_dirty(root);
    Ok(())
}

/// Up to `limit` of project `root`'s memories matching `query`, by their words. The person's own user-wide memories
/// are never included.
pub async fn search(root: &str, query: &str, limit: usize) -> Result<Vec<String>, String> {
    if !crate::read_state(root).await.enabled {
        return Err("memory is off for this project".to_owned());
    }
    Ok(crate::recall(root, query, None, None)
        .await
        .into_iter()
        .filter(|e| !e.user_wide)
        .take(limit)
        .map(|e| e.text)
        .collect())
}
