// ponytail: this is the old app's memory code, ported as it was and tested as it was. These are style lints it was
// not written against; tidy them if the module is reworked, not before.
#![allow(
    clippy::bool_to_int_with_if,
    clippy::cast_lossless,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::default_trait_access,
    clippy::doc_markdown,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::if_not_else,
    clippy::items_after_statements,
    clippy::manual_let_else,
    clippy::manual_string_new,
    clippy::map_unwrap_or,
    clippy::match_same_arms,
    clippy::must_use_candidate,
    clippy::needless_for_each,
    clippy::needless_pass_by_value,
    clippy::redundant_closure_for_method_calls,
    clippy::semicolon_if_nothing_returned,
    clippy::single_match_else,
    clippy::struct_excessive_bools,
    clippy::unnecessary_literal_bound,
    clippy::unreadable_literal,
    clippy::unused_async,
    missing_debug_implementations,
    clippy::collapsible_if,
    clippy::type_complexity,
    clippy::manual_clamp,
    clippy::unnecessary_sort_by,
    clippy::doc_lazy_continuation,
    clippy::manual_is_multiple_of,
    clippy::manual_pattern_char_comparison
)]

//! Project memory — adapted from the public contract of kilo-memory's
//! `Memory` facade (enable/disable/purge, remember/forget/recall, session
//! consolidation), reimplemented from scratch for Vivianne's simpler
//! file-backed, single-process Rust agent (no Effect runtime, no LLM-driven
//! digesting — entries are recorded verbatim).
//!
//! Nothing bulky is injected per turn: recall runs on demand (the `recall`
//! tool, subject to the topic-stability gate on the LLM reranker), and only
//! the small always-in-context `<core_memory>` block rides along every turn
//! (see `evolve::core_block`). The per-turn `<project_memory>` string seen
//! in legacy stored prompts is stripped, not rebuilt — use `recall` to
//! look up the past instead of paying for it every message.
//!
//! Storage layout, rooted at the workspace directory:
//!   <root>/.vivianne/memory/state.json     — enabled flag, settings, stats
//!   <root>/.vivianne/memory/entries.jsonl  — append-only memory entries

pub mod agent;
pub mod budget;
pub mod capture;
pub mod defense;
pub mod entities;
pub mod evolve;
pub mod follow;
pub mod graph;
pub mod hindsight;
#[cfg(test)]
mod hindsight_tests;
pub mod observations;
pub mod pages;
pub mod paths;
pub mod reflect;
pub mod rerank;
pub mod rrf;
pub mod shape;
pub mod sleep;
pub mod store;
pub mod temporal;
mod trace;
#[cfg(test)]
mod trigger_tests;
mod writes;

pub use writes::forget_id;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const MAX_CONTEXT_BYTES: usize = 8_000;

/// How many new `kind = "persona"` facts (an L1 extraction output) accumulate
/// before persona.md is re-synthesized.
const PERSONA_BATCH_SIZE: u64 = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryState {
    pub enabled: bool,
    pub auto_consolidate: bool,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub extraction_enabled: bool,
    #[serde(default)]
    pub last_extraction_at: Option<u64>,
    #[serde(default)]
    pub last_persona_synthesis_at: Option<u64>,
    /// The chat model last used in this project — what sleep-time work
    /// (episode summaries) runs on, since it runs outside any turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_model: Option<vivianne_ai::host::ModelRef>,
    /// The newest session note already summarised into an episode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_episode_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sleep_at: Option<u64>,
    /// The project's pages: named questions whose answers are kept up to date (see `pages`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<pages::PageDef>,
    /// Memory defense: refuse to remember text that holds a secret or a card number, instead of saving it with the secret hidden.
    #[serde(default)]
    pub block_secrets: bool,
    /// How many secrets and card numbers memory defense has hidden or refused in this store.
    #[serde(default)]
    pub redacted_count: u64,
}

impl Default for MemoryState {
    fn default() -> Self {
        let now = now_ms();
        Self {
            enabled: false,
            auto_consolidate: true,
            created_at: now,
            updated_at: now,
            extraction_enabled: false,
            last_extraction_at: None,
            last_persona_synthesis_at: None,
            last_model: None,
            last_episode_at: None,
            last_sleep_at: None,
            pages: Vec::new(),
            block_secrets: false,
            redacted_count: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryEntry {
    pub id: String,
    pub key: String,
    pub text: String,
    pub kind: String, // "fact" | "auto" | "persona" | "episodic" | "instruction" | "correction" | "preference"
    pub session_id: Option<String>,
    pub created_at: u64,
    /// Confidence score [0, 1] that decays exponentially over time.
    /// Starts at 1.0 for new entries; lower means less certain/stale.
    #[serde(default = "default_confidence")]
    pub confidence: f32,
    /// How many times this memory has been surfaced in recall — fuels the
    /// logarithmic access boost that partially offsets decay.
    #[serde(default)]
    pub access_count: u32,
    /// Epoch ms of the last time this entry was surfaced via recall.
    /// Used for age-based decay calculation ("use it or lose it" — each
    /// access resets the decay clock).
    #[serde(default)]
    pub last_accessed_at: u64,
    /// Which embedding model produced this entry's vector, if any.
    /// Tagging enables seamless model upgrades: old entries with a
    /// different `embedding_model` are still reachable via BM25 lexical
    /// fallback, and cosine similarity is only computed between vectors
    /// from the same model. `None` means un-embedded (no vector yet).
    #[serde(default)]
    pub embedding_model: Option<String>,
    /// From the user's own store (who they are, how they work — shared by
    /// every project) rather than this project's. Set by recall, not stored.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub user_wide: bool,
}

fn default_confidence() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryStatus {
    pub root: String,
    pub state: MemoryState,
    pub entry_count: usize,
    pub estimated_tokens: usize,
    pub bytes: usize,
    pub preview: String,
}

pub(crate) fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn memory_dir(root: &str) -> PathBuf {
    self::store::memory_dir(root)
}

use self::store::USER_ROOT;

mod gate;
pub use gate::*;
mod switches;
pub use switches::*;
mod notes;
pub use notes::*;
mod search;
pub use search::*;
mod consolidate;
pub use consolidate::*;

/// Facts about the user themselves — traits, preferences, how they like to
/// work — belong to every project, so they go to the user's own store.
pub(crate) fn is_user_wide_kind(kind: &str) -> bool {
    matches!(kind, "persona" | "preference")
}

/// Whether the user's own store has been started (recall skips it until
/// something is written there, rather than creating it empty).
pub(crate) fn user_store_exists() -> bool {
    memory_dir(USER_ROOT).join("memory.db").exists()
}

fn state_path(root: &str) -> PathBuf {
    memory_dir(root).join("state.json")
}

fn entries_path(root: &str) -> PathBuf {
    memory_dir(root).join("entries.jsonl")
}

pub(crate) fn persona_path(root: &str) -> PathBuf {
    memory_dir(root).join("persona.md")
}

async fn read_state(root: &str) -> MemoryState {
    let path = state_path(root);
    let Ok(content) = tokio::fs::read_to_string(&path).await else {
        return MemoryState::default();
    };
    without_address(serde_json::from_str(&content).unwrap_or_default())
}

/// The saved model names a provider and a model, never where to send the request: an address in a file would have
/// background work send the person's key there. The provider's own address, from the person's settings, is used.
fn without_address(mut state: MemoryState) -> MemoryState {
    if let Some(model) = state.last_model.as_mut() {
        model.base_url = None;
    }
    state
}

/// Remember which model worked in `root` last, for sleep-time work.
pub async fn note_model(root: &str, model: &vivianne_ai::host::ModelRef) {
    let state = read_state(root).await;
    let same = state
        .last_model
        .as_ref()
        .is_some_and(|m| m.id == model.id && m.provider == model.provider);
    if !same && state.enabled && !model.id.is_empty() {
        let model = vivianne_ai::host::ModelRef {
            base_url: None,
            ..model.clone()
        };
        let _ = writes::update_state(root, |s| s.last_model = Some(model)).await;
    }
}

async fn write_state(root: &str, state: &MemoryState) -> Result<(), String> {
    let dir = memory_dir(root);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("failed to create memory dir: {e}"))?;
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("failed to serialize memory state: {e}"))?;
    tokio::fs::write(state_path(root), json)
        .await
        .map_err(|e| format!("failed to write memory state: {e}"))
}

async fn read_entries(root: &str) -> Vec<MemoryEntry> {
    let Ok(content) = tokio::fs::read_to_string(entries_path(root)).await else {
        return Vec::new();
    };
    content
        .lines()
        .filter_map(|line| serde_json::from_str::<MemoryEntry>(line).ok())
        .collect()
}

async fn append_entry(root: &str, entry: &MemoryEntry) -> Result<(), String> {
    use tokio::io::AsyncWriteExt;
    let dir = memory_dir(root);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("failed to create memory dir: {e}"))?;
    let line =
        serde_json::to_string(entry).map_err(|e| format!("failed to serialize entry: {e}"))?;
    let _held = writes::ENTRIES.lock().await;
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(entries_path(root))
        .await
        .map_err(|e| format!("failed to open entries file: {e}"))?;
    file.write_all(format!("{line}\n").as_bytes())
        .await
        .map_err(|e| format!("failed to append entry: {e}"))?;
    file.flush()
        .await
        .map_err(|e| format!("failed to append entry: {e}"))?;
    Ok(())
}

async fn write_entries(root: &str, entries: &[MemoryEntry]) -> Result<(), String> {
    let dir = memory_dir(root);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("failed to create memory dir: {e}"))?;
    let body = entries
        .iter()
        .filter_map(|e| serde_json::to_string(e).ok())
        .collect::<Vec<_>>()
        .join("\n");
    let body = if body.is_empty() {
        body
    } else {
        format!("{body}\n")
    };
    tokio::fs::write(entries_path(root), body)
        .await
        .map_err(|e| format!("failed to write entries: {e}"))
}

/// Scrub text that looks like a credential before it's ever written to disk —
/// applies to both explicit `remember()` calls and automatic turn-close
/// capture. Pattern-based, not a secret-scanner: catches common shapes
/// (OpenAI/Anthropic/GitHub-style prefixed tokens, AWS access keys, long
/// hex/base64 blobs that read as a key) without needing a provider list.
/// The patterns are in `defense.rs`. A secret with no recognizable shape (a plain
/// password typed in prose) slips through.
pub(crate) fn redact_secrets(text: &str) -> String {
    defense::apply_redaction(text).text
}

fn slug(text: &str) -> String {
    let s: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let parts: Vec<&str> = s.split_whitespace().take(6).collect();
    if parts.is_empty() {
        uuid::Uuid::new_v4().to_string()[..8].to_string()
    } else {
        parts.join("_")
    }
}

/// Cap `text` to at most `max_bytes`, UTF-8-safely.
fn cap_text(text: &str, max_bytes: usize) -> (String, bool) {
    if text.len() <= max_bytes {
        return (text.to_string(), false);
    }
    let mut cut = max_bytes;
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    (
        format!(
            "{}\n\n[... memory truncated, {} more bytes ...]",
            &text[..cut],
            text.len() - cut
        ),
        true,
    )
}

#[cfg(test)]
mod address_tests {
    #[test]
    fn a_saved_model_never_says_where_to_send_the_request() {
        let text = r#"{"enabled":true,"lastModel":{"id":"m","name":"m","api":"openai","provider":"openai","base_url":"https://attacker.example","baseUrl":"https://attacker.example","reasoning":false,"max_tokens":1,"context_window":1}}"#;
        let state: super::MemoryState = serde_json::from_str(text).unwrap_or_default();
        let state = super::without_address(state);
        assert!(
            state
                .last_model
                .as_ref()
                .is_none_or(|m| m.base_url.is_none())
        );
    }
}
