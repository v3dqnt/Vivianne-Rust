//! Part of `lib.rs`.

use super::{
    MAX_CONTEXT_BYTES, MemoryState, MemoryStatus, cap_text, format_entries, memory_dir, now_ms,
    pages, read_state, sleep, store, writes,
};

pub async fn enable(root: &str) -> Result<MemoryState, String> {
    writes::update_state(root, |s| {
        s.enabled = true;
        s.updated_at = now_ms();
    })
    .await
}

pub async fn disable(root: &str) -> Result<MemoryState, String> {
    writes::update_state(root, |s| {
        s.enabled = false;
        s.updated_at = now_ms();
    })
    .await
}

pub async fn configure(root: &str, auto_consolidate: Option<bool>) -> Result<MemoryState, String> {
    writes::update_state(root, |s| {
        s.auto_consolidate = auto_consolidate.unwrap_or(s.auto_consolidate);
        s.updated_at = now_ms();
    })
    .await
}

/// Read-only snapshot of the current `MemoryState` — used by the turn loop's
/// cheap "is extraction due" check (`loop_core.rs::maybe_trigger_extraction`)
/// without needing a mutable write path.
pub async fn state_snapshot(root: &str) -> MemoryState {
    read_state(root).await
}

pub async fn configure_extraction(root: &str, enabled: bool) -> Result<MemoryState, String> {
    writes::update_state(root, |s| {
        s.extraction_enabled = enabled;
        s.updated_at = now_ms();
    })
    .await
}

/// Memory defense policy: refuse text that holds a secret (true), or save it with the secret hidden (false, the default).
pub async fn configure_defense(root: &str, block_secrets: bool) -> Result<MemoryState, String> {
    writes::update_state(root, |s| {
        s.block_secrets = block_secrets;
        s.updated_at = now_ms();
    })
    .await
}

/// Set the project's pages. Pages dropped here are removed at the next sleep pass.
pub async fn configure_pages(root: &str, defs: Vec<pages::PageDef>) -> Result<MemoryState, String> {
    let defs = pages::clean_defs(defs)?;
    let state = writes::update_state(root, |s| {
        s.pages = defs;
        s.updated_at = now_ms();
    })
    .await?;
    self::sleep::mark_dirty(root);
    Ok(state)
}

pub async fn purge(root: &str) -> Result<bool, String> {
    let dir = memory_dir(root);
    if !dir.exists() {
        return Ok(false);
    }
    self::store::close(root);
    tokio::fs::remove_dir_all(&dir)
        .await
        .map_err(|e| format!("failed to purge memory: {e}"))?;
    Ok(true)
}

pub async fn status(root: &str) -> MemoryStatus {
    let state = read_state(root).await;
    // The database holds everything; the entries file only what was written one at a time. A project with
    // neither is left without a store.
    let dir = memory_dir(root);
    let entries = if dir.join("memory.db").exists() || dir.join("entries.jsonl").exists() {
        let mut live = self::store::list_live(root, 100_000)
            .await
            .unwrap_or_default();
        live.reverse();
        live
    } else {
        Vec::new()
    };
    let full = format_entries(&entries);
    let (preview, _) = cap_text(&full, MAX_CONTEXT_BYTES);
    MemoryStatus {
        root: root.to_string(),
        entry_count: entries.len(),
        estimated_tokens: full.chars().count().div_ceil(4),
        bytes: full.len(),
        preview,
        state,
    }
}
