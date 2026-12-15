//! SQLite-backed memory storage — replaces the flat `entries.jsonl` store with
//! a real FTS5 (BM25) index plus an optional embedding column for vector
//! search. Ported ideas (not code) from TencentDB-Agent-Memory's SQLite
//! backend: external-content FTS5 table kept in sync via triggers, RRF-style
//! hybrid retrieval (see `rrf.rs`) over BM25 rank + cosine rank.
//!
//! Connection caching: connections are cached per `root` so subsequent
//! operations reuse them instead of opening a new one (cold page cache,
//! schema re-init, WAL checkpoint state) on every call. Recall reads the
//! project's store and the user's own (`USER_ROOT`) on every turn, so a few
//! are kept open at once.
//!
//! Vector search: each embedding model gets a sqlite-vec `vec0` index kept in
//! step with `memories` by triggers. Past `VEC_INDEX_MIN_ROWS` vectors, recall
//! asks it for the nearest neighbours instead of scanning every row.

use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use super::MemoryEntry;
use super::graph::{Edge, EdgeKind};

mod init;
pub(crate) use init::*;
mod entries;
pub use entries::*;

/// The `root` of the user's own memory — who they are and how they like to
/// work, shared by every project — rather than a project folder's.
pub const USER_ROOT: &str = "<user>";

/// Open connections by `root`. Thread-safe through `Mutex`; use `with_conn`
/// to access them from inside `spawn_blocking` closures.
static DB_CACHE: OnceLock<Mutex<HashMap<String, Connection>>> = OnceLock::new();

/// How many stores stay open: the project in use, the user's, and room for
/// a second project's agents.
const MAX_OPEN_STORES: usize = 4;

/// Below this many vectors a scan is as quick as the index and needs no
/// oversampling to survive the validity filter.
const VEC_INDEX_MIN_ROWS: i64 = 1_000;

/// sqlite-vec's ceiling on `k` in one KNN query.
const VEC_MAX_K: i64 = 4_096;

/// The columns `row_to_entry` reads, on `memories` aliased as `m`.
const ENTRY_COLS_M: &str = "m.id, m.key, m.text, m.kind, m.session_id, m.created_at, m.confidence, m.access_count, m.last_accessed_at, m.embedding_model";

/// The condition for "live now": not closed, not archived.
const LIVE: &str = "invalid_at IS NULL AND archived_at IS NULL";

type ExtensionInit = unsafe extern "C" fn(
    *mut rusqlite::ffi::sqlite3,
    *mut *mut std::os::raw::c_char,
    *const rusqlite::ffi::sqlite3_api_routines,
) -> std::os::raw::c_int;

// ── Memory edges (graph) CRUD ─────────────────────────────────────────────

/// Serialize an EdgeKind into a (kind_name, kind_json) pair for SQLite storage.
/// The `kind` column stores the enum variant name for fast filtering; `kind_json`
/// stores the full JSON representation including variant data (e.g. weight, tag).
fn edge_kind_to_row(kind: &EdgeKind) -> (String, String) {
    let name = match kind {
        EdgeKind::HasTag { .. } => "HasTag".to_string(),
        EdgeKind::InCluster { .. } => "InCluster".to_string(),
        EdgeKind::RelatesTo { .. } => "RelatesTo".to_string(),
        EdgeKind::Supersedes => "Supersedes".to_string(),
        EdgeKind::Contradicts => "Contradicts".to_string(),
        EdgeKind::DerivedFrom => "DerivedFrom".to_string(),
    };
    let json = serde_json::to_string(kind).unwrap_or_default();
    (name, json)
}

/// Deserialize an EdgeKind from (kind_name, kind_json) stored in SQLite.
/// Falls back to RelatesTo on deserialization failure.
fn row_to_edge_kind(kind_name: &str, kind_json: &str) -> EdgeKind {
    if !kind_json.is_empty() {
        if let Ok(k) = serde_json::from_str(kind_json) {
            return k;
        }
    }
    // Fallback: infer from kind_name if JSON is missing (legacy entries)
    match kind_name {
        "HasTag" => EdgeKind::HasTag { tag: String::new() },
        "InCluster" => EdgeKind::InCluster {
            cluster_id: String::new(),
        },
        "Supersedes" => EdgeKind::Supersedes,
        "Contradicts" => EdgeKind::Contradicts,
        "DerivedFrom" => EdgeKind::DerivedFrom,
        _ => EdgeKind::RelatesTo { weight: 0.7 },
    }
}

/// Insert a directed edge between two memory entries. If an edge with the
/// same source/target/kind already exists (UNIQUE constraint), it's a no-op.
pub async fn insert_edge(root: &str, edge: &Edge) -> Result<(), String> {
    let root = root.to_string();
    let edge = edge.clone();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let (kind_name, kind_json) = edge_kind_to_row(&edge.kind);
            conn.execute(
                "INSERT OR IGNORE INTO memory_edges (source, target, kind, kind_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    edge.source,
                    edge.target,
                    kind_name,
                    kind_json,
                    edge.created_at as i64
                ],
            )
            .map_err(|e| format!("failed to insert edge: {e}"))?;
            Ok(())
        })
    })
    .await
    .map_err(|e| format!("edge insert task panicked: {e}"))?
}

/// Delete all edges where the given entry id is the source (outgoing edges).
pub async fn delete_outgoing_edges(root: &str, entry_id: &str) -> Result<usize, String> {
    let root = root.to_string();
    let entry_id = entry_id.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.execute(
                "DELETE FROM memory_edges WHERE source = ?1",
                params![entry_id],
            )
            .map_err(|e| format!("failed to delete edges: {e}"))
        })
    })
    .await
    .map_err(|e| format!("edge delete task panicked: {e}"))?
}

/// Load edges that touch any of the given entry IDs (incoming or outgoing)
/// in one query — the per-hop fetch behind recall's cascade traversal, so
/// the step costs `ids.size`-indexed lookups instead of a full edge-table
/// scan every turn.
pub async fn edges_touching(root: &str, ids: &[String]) -> Result<Vec<Edge>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let root = root.to_string();
    let ids = ids.to_vec();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let placeholders: Vec<String> = (0..ids.len()).map(|i| format!("?{}", i + 1)).collect();
            let sql = format!(
                "SELECT source, target, kind, kind_json, created_at FROM memory_edges \
                 WHERE source IN ({p}) OR target IN ({p})",
                p = placeholders.join(", ")
            );
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| format!("failed to prepare edge query: {e}"))?;
            let params: Vec<&dyn rusqlite::types::ToSql> = ids
                .iter()
                .map(|s| s as &dyn rusqlite::types::ToSql)
                .collect();
            let rows = stmt
                .query_map(params.as_slice(), |row| {
                    let source: String = row.get(0)?;
                    let target: String = row.get(1)?;
                    let kind_name: String = row.get(2)?;
                    let kind_json: Option<String> = row.get(3)?;
                    let created_at: i64 = row.get(4)?;
                    let kind = row_to_edge_kind(&kind_name, kind_json.as_deref().unwrap_or(""));
                    Ok(Edge {
                        source,
                        target,
                        kind,
                        created_at: created_at as u64,
                    })
                })
                .map_err(|e| format!("failed to query edges: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("failed to read edges: {e}"))
        })
    })
    .await
    .map_err(|e| format!("edge query task panicked: {e}"))?
}

/// Load edges where source (outgoing) or target (incoming) matches the given
/// entry id. Used by the frontend/review tool to show an entry's connections.
pub async fn edges_for_entry(root: &str, entry_id: &str) -> Result<Vec<Edge>, String> {
    let root = root.to_string();
    let entry_id = entry_id.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare("SELECT source, target, kind, kind_json, created_at FROM memory_edges WHERE source = ?1 OR target = ?1")
                .map_err(|e| format!("failed to prepare edge query: {e}"))?;
            let rows = stmt
                .query_map(params![entry_id], |row| {
                    let source: String = row.get(0)?;
                    let target: String = row.get(1)?;
                    let kind_name: String = row.get(2)?;
                    let kind_json: Option<String> = row.get(3)?;
                    let created_at: i64 = row.get(4)?;
                    let kind = row_to_edge_kind(&kind_name, kind_json.as_deref().unwrap_or(""));
                    Ok(Edge { source, target, kind, created_at: created_at as u64 })
                })
                .map_err(|e| format!("failed to query edges: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("failed to read edges: {e}"))
        })
    })
    .await
    .map_err(|e| format!("edge query task panicked: {e}"))?
}

/// Load entries with a given scene_name, newest first, capped at `limit`.
pub async fn entries_with_scene(
    root: &str,
    scene_name: &str,
    limit: usize,
) -> Result<Vec<MemoryEntry>, String> {
    let root = root.to_string();
    let scene_name = scene_name.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, key, text, kind, session_id, created_at, confidence, access_count, last_accessed_at, embedding_model
                     FROM memories WHERE scene_name IS NOT NULL AND LOWER(scene_name) = ?1 AND invalid_at IS NULL AND archived_at IS NULL
                     ORDER BY created_at DESC LIMIT ?2",
                )
                .map_err(|e| format!("failed to prepare scene query: {e}"))?;
            let rows = stmt
                .query_map(params![scene_name, limit as i64], row_to_entry)
                .map_err(|e| format!("failed to query entries by scene: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("failed to read entries: {e}"))
        })
    })
    .await
    .map_err(|e| format!("scene query task panicked: {e}"))?
}

/// Live entries whose time (when it happened, else when it was learned) falls in `[start, end)`, newest first.
pub async fn entries_in_window(
    root: &str,
    start: u64,
    end: u64,
    limit: usize,
) -> Result<Vec<MemoryEntry>, String> {
    let root = root.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, key, text, kind, session_id, created_at, confidence, access_count, last_accessed_at, embedding_model
                     FROM memories WHERE COALESCE(occurred_at, created_at) >= ?1 AND COALESCE(occurred_at, created_at) < ?2
                       AND invalid_at IS NULL AND archived_at IS NULL ORDER BY COALESCE(occurred_at, created_at) DESC LIMIT ?3",
                )
                .map_err(|e| format!("failed to prepare query: {e}"))?;
            let rows = stmt.query_map(params![start as i64, end as i64, limit as i64], row_to_entry).map_err(|e| format!("failed to query window: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("failed to read window: {e}"))
        })
    })
    .await
    .map_err(|e| format!("query task panicked: {e}"))?
}

/// When each of these entries happened (or was learned), by id.
pub async fn times_of(
    root: &str,
    ids: &[String],
) -> Result<std::collections::HashMap<String, u64>, String> {
    if ids.is_empty() {
        return Ok(Default::default());
    }
    let root = root.to_string();
    let ids = ids.to_vec();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let placeholders: Vec<String> = (0..ids.len()).map(|i| format!("?{}", i + 1)).collect();
            let sql = format!(
                "SELECT id, COALESCE(occurred_at, created_at) FROM memories WHERE id IN ({})",
                placeholders.join(", ")
            );
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| format!("failed to prepare query: {e}"))?;
            let params: Vec<&dyn rusqlite::types::ToSql> = ids
                .iter()
                .map(|s| s as &dyn rusqlite::types::ToSql)
                .collect();
            let rows = stmt
                .query_map(params.as_slice(), |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64))
                })
                .map_err(|e| format!("failed to query times: {e}"))?;
            rows.collect::<Result<_, _>>()
                .map_err(|e| format!("failed to read times: {e}"))
        })
    })
    .await
    .map_err(|e| format!("query task panicked: {e}"))?
}

/// Load multiple memory entries by their IDs in one query.
pub async fn get_entries_by_ids(root: &str, ids: &[String]) -> Result<Vec<MemoryEntry>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let root = root.to_string();
    let ids = ids.to_vec();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            // Build parameterized IN clause
            let placeholders: Vec<String> = (0..ids.len()).map(|i| format!("?{}", i + 1)).collect();
            let sql = format!(
                "SELECT id, key, text, kind, session_id, created_at, confidence, access_count, last_accessed_at, embedding_model
                 FROM memories WHERE id IN ({}) AND invalid_at IS NULL AND archived_at IS NULL",
                placeholders.join(", ")
            );
            let mut stmt = conn.prepare(&sql).map_err(|e| format!("failed to prepare query: {e}"))?;
            let params: Vec<&dyn rusqlite::types::ToSql> = ids.iter().map(|s| s as &dyn rusqlite::types::ToSql).collect();
            let rows = stmt
                .query_map(params.as_slice(), row_to_entry)
                .map_err(|e| format!("failed to query entries by ids: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("failed to read entries: {e}"))
        })
    })
    .await
    .map_err(|e| format!("query task panicked: {e}"))?
}

/// Archive a live fact: still true, but unused for long enough that recall
/// stops offering it. It stays on record for "as of" questions.
pub async fn archive_entry(root: &str, id: &str, at: u64) -> Result<(), String> {
    let root = root.to_string();
    let id = id.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.execute(
                &format!("UPDATE memories SET archived_at = ?1 WHERE id = ?2 AND {LIVE}"),
                params![at as i64, id],
            )
            .map_err(|e| format!("failed to archive memory: {e}"))?;
            Ok(())
        })
    })
    .await
    .map_err(|e| format!("archive task panicked: {e}"))?
}

/// Every live fact, with its vector when it has one from `model` — the
/// sleep-time pass's view of the store.
pub async fn live_entries(
    root: &str,
    model: &str,
) -> Result<Vec<(MemoryEntry, Option<Vec<f32>>)>, String> {
    let root = root.to_string();
    let model = model.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT {ENTRY_COLS_M}, CASE WHEN m.embedding_model = ?1 THEN m.embedding END AS vec
                     FROM memories m WHERE m.invalid_at IS NULL AND m.archived_at IS NULL
                     ORDER BY m.created_at ASC"
                ))
                .map_err(|e| format!("failed to prepare query: {e}"))?;
            let rows = stmt
                .query_map(params![model], |row| {
                    let blob: Option<Vec<u8>> = row.get("vec")?;
                    Ok((row_to_entry(row)?, blob.map(|b| decode_embedding(&b))))
                })
                .map_err(|e| format!("failed to query memories: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("failed to read memories: {e}"))
        })
    })
    .await
    .map_err(|e| format!("query task panicked: {e}"))?
}

/// Live facts with no vector from `model` (never embedded, or embedded by a
/// model since replaced), oldest first.
pub async fn needing_embedding(
    root: &str,
    model: &str,
    limit: usize,
) -> Result<Vec<MemoryEntry>, String> {
    let root = root.to_string();
    let model = model.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT {ENTRY_COLS_M} FROM memories m
                     WHERE m.invalid_at IS NULL AND m.archived_at IS NULL
                       AND (m.embedding IS NULL OR m.embedding_model IS NULL OR m.embedding_model != ?1)
                     ORDER BY m.created_at ASC LIMIT ?2"
                ))
                .map_err(|e| format!("failed to prepare query: {e}"))?;
            let rows = stmt
                .query_map(params![model, limit as i64], row_to_entry)
                .map_err(|e| format!("failed to query memories: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("failed to read memories: {e}"))
        })
    })
    .await
    .map_err(|e| format!("query task panicked: {e}"))?
}

pub async fn embedded_count(root: &str) -> Result<i64, String> {
    let root = root.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM memories WHERE embedding IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .map_err(|e| format!("failed to count embedded memories: {e}"))
        })
    })
    .await
    .map_err(|e| format!("count task panicked: {e}"))?
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
