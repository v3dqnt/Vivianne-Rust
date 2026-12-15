//! Part of `store.rs`.

use super::{
    LIVE, MemoryEntry, VEC_INDEX_MIN_ROWS, build_fts_query, cosine, decode_embedding,
    encode_embedding, ensure_vec_index, knn, params, row_to_entry, valid_clause, with_conn,
};

pub async fn insert_entry(root: &str, entry: &MemoryEntry) -> Result<(), String> {
    let root = root.to_string();
    let entry = entry.clone();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO memories (id, key, text, kind, scene_name, embedding, embedding_model, session_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, NULL,
                         COALESCE((SELECT embedding FROM memories WHERE id = ?1), NULL),
                         COALESCE((SELECT embedding_model FROM memories WHERE id = ?1), NULL),
                         ?5, ?6, ?6)",
                params![entry.id, entry.key, entry.text, entry.kind, entry.session_id, entry.created_at as i64],
            )
            .map_err(|e| format!("failed to insert memory: {e}"))?;
            Ok(())
        })
    })
    .await
    .map_err(|e| format!("insert task panicked: {e}"))?
}

/// Same as `insert_entry` but also sets `scene_name` — used by L1 extraction,
/// which assigns a scene per fact in the same LLM call (see `agent::memory`).
pub async fn insert_entry_with_scene(
    root: &str,
    entry: &MemoryEntry,
    scene_name: Option<&str>,
) -> Result<(), String> {
    let root = root.to_string();
    let entry = entry.clone();
    let scene_name = scene_name.map(|s| s.to_string());
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO memories (id, key, text, kind, scene_name, embedding, embedding_model, session_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5,
                         COALESCE((SELECT embedding FROM memories WHERE id = ?1), NULL),
                         COALESCE((SELECT embedding_model FROM memories WHERE id = ?1), NULL),
                         ?6, ?7, ?7)",
                params![entry.id, entry.key, entry.text, entry.kind, scene_name, entry.session_id, entry.created_at as i64],
            )
            .map_err(|e| format!("failed to insert memory: {e}"))?;
            Ok(())
        })
    })
    .await
    .map_err(|e| format!("insert task panicked: {e}"))?
}

/// Count rows of a given `kind` created after `after_ms` — used to check
/// extraction batch thresholds without loading full rows.
pub async fn count_since(root: &str, kind: &str, after_ms: u64) -> Result<i64, String> {
    let root = root.to_string();
    let kind = kind.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM memories WHERE kind = ?1 AND created_at > ?2",
                params![kind, after_ms as i64],
                |r| r.get(0),
            )
            .map_err(|e| format!("failed to count memories: {e}"))
        })
    })
    .await
    .map_err(|e| format!("count task panicked: {e}"))?
}

/// Rows of a given `kind` created after `after_ms`, oldest first, capped at
/// `limit` — the batch L1 extraction pulls from.
pub async fn entries_since(
    root: &str,
    kind: &str,
    after_ms: u64,
    limit: usize,
) -> Result<Vec<MemoryEntry>, String> {
    let root = root.to_string();
    let kind = kind.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare("SELECT id, key, text, kind, session_id, created_at, confidence, access_count, last_accessed_at, embedding_model FROM memories WHERE kind = ?1 AND created_at > ?2 ORDER BY created_at ASC LIMIT ?3")
                .map_err(|e| format!("failed to prepare query: {e}"))?;
            let rows = stmt
                .query_map(params![kind, after_ms as i64, limit as i64], row_to_entry)
                .map_err(|e| format!("failed to query memories: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("failed to read memories: {e}"))
        })
    })
    .await
    .map_err(|e| format!("query task panicked: {e}"))?
}

/// Most-recent entries of a given `kind`, capped at `limit` — persona
/// synthesis pulls its source facts this way (most recent first).
pub async fn recent_by_kind(
    root: &str,
    kind: &str,
    limit: usize,
) -> Result<Vec<MemoryEntry>, String> {
    let root = root.to_string();
    let kind = kind.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare("SELECT id, key, text, kind, session_id, created_at, confidence, access_count, last_accessed_at, embedding_model FROM memories WHERE kind = ?1 AND invalid_at IS NULL AND archived_at IS NULL ORDER BY created_at DESC LIMIT ?2")
                .map_err(|e| format!("failed to prepare query: {e}"))?;
            let rows = stmt
                .query_map(params![kind, limit as i64], row_to_entry)
                .map_err(|e| format!("failed to query memories: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("failed to read memories: {e}"))
        })
    })
    .await
    .map_err(|e| format!("query task panicked: {e}"))?
}

/// Scene names ranked by recency of their most recent member fact, each with
/// its total fact count — the "L2" free byproduct of L1 extraction's
/// per-fact scene tagging (see `agent::memory::run_l1_extraction`).
pub async fn scene_summary(root: &str, limit: usize) -> Result<Vec<(String, i64)>, String> {
    let root = root.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT scene_name, COUNT(*) as cnt FROM memories
                     WHERE scene_name IS NOT NULL AND scene_name != ''
                     GROUP BY scene_name ORDER BY MAX(created_at) DESC LIMIT ?1",
                )
                .map_err(|e| format!("failed to prepare query: {e}"))?;
            let rows = stmt
                .query_map(params![limit as i64], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(|e| format!("failed to query scenes: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("failed to read scenes: {e}"))
        })
    })
    .await
    .map_err(|e| format!("scene query task panicked: {e}"))?
}

pub async fn delete_matching(root: &str, query: &str) -> Result<usize, String> {
    let root = root.to_string();
    let query = query.to_lowercase();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let n = conn
                .execute(
                    "DELETE FROM memories WHERE instr(lower(text), ?1) > 0 OR instr(lower(key), ?1) > 0",
                    params![query],
                )
                .map_err(|e| format!("failed to delete memories: {e}"))?;
            Ok(n)
        })
    })
    .await
    .map_err(|e| format!("delete task panicked: {e}"))?
}

/// What is currently believed, newest first: not closed, not archived.
/// With the fields recall ranks on (confidence, how often it's been used).
pub async fn list_live(root: &str, limit: usize) -> Result<Vec<MemoryEntry>, String> {
    let root = root.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT * FROM memories WHERE {LIVE} ORDER BY created_at DESC LIMIT ?1"
                ))
                .map_err(|e| format!("failed to prepare query: {e}"))?;
            let rows = stmt
                .query_map(params![limit as i64], row_to_entry)
                .map_err(|e| format!("failed to query memories: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("failed to read memories: {e}"))
        })
    })
    .await
    .map_err(|e| format!("query task panicked: {e}"))?
}

pub async fn all_entries(root: &str) -> Result<Vec<MemoryEntry>, String> {
    let root = root.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare("SELECT id, key, text, kind, session_id, created_at, confidence, access_count, last_accessed_at, embedding_model FROM memories ORDER BY created_at ASC")
                .map_err(|e| format!("failed to prepare query: {e}"))?;
            let rows = stmt
                .query_map([], row_to_entry)
                .map_err(|e| format!("failed to query memories: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("failed to read memories: {e}"))
        })
    })
    .await
    .map_err(|e| format!("query task panicked: {e}"))?
}

/// BM25 lexical search via FTS5, best match first. Returns an empty vec
/// (not an error) when the query has no usable tokens or nothing matches —
/// callers fall back to other strategies rather than surfacing a failure.
pub async fn search_fts(
    root: &str,
    query_text: &str,
    limit: usize,
) -> Result<Vec<MemoryEntry>, String> {
    search_fts_at(root, query_text, limit, None).await
}

/// `search_fts` over the facts that were true at `as_of` (ms since epoch),
/// or that are true now for `None`.
pub async fn search_fts_at(
    root: &str,
    query_text: &str,
    limit: usize,
    as_of: Option<u64>,
) -> Result<Vec<MemoryEntry>, String> {
    let Some(fts_query) = build_fts_query(query_text) else {
        return Ok(Vec::new());
    };
    let root = root.to_string();
    let valid = valid_clause("m", as_of);
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT m.id, m.key, m.text, m.kind, m.session_id, m.created_at, m.confidence, m.access_count, m.last_accessed_at, m.embedding_model
                     FROM memories_fts
                     JOIN memories m ON m.rowid = memories_fts.rowid
                     WHERE memories_fts MATCH ?1 AND {valid}
                     ORDER BY bm25(memories_fts) ASC
                     LIMIT ?2"
                ))
                .map_err(|e| format!("failed to prepare fts query: {e}"))?;
            let rows = stmt
                .query_map(params![fts_query, limit as i64], row_to_entry)
                .map_err(|e| format!("fts search failed: {e}"))?;
            // A malformed MATCH query (e.g. stray FTS5 syntax) should degrade to
            // "no lexical hits" rather than bubble up and kill hybrid recall.
            Ok(rows.filter_map(|r| r.ok()).collect())
        })
    })
    .await
    .map_err(|e| format!("fts task panicked: {e}"))?
}

/// Cosine-similarity vector search, best match first: sqlite-vec's KNN once
/// the store is big enough to need it, else a scan of every embedded row.
///
/// Only compares against entries whose `embedding_model` matches the current
/// `EMBEDDING_MODEL` — legacy vectors from a different model are still
/// reachable via BM25 lexical fallback (no apples-to-oranges cosine
/// comparison across vector spaces).
pub async fn search_vector(
    root: &str,
    query_embedding: &[f32],
    limit: usize,
) -> Result<Vec<MemoryEntry>, String> {
    Ok(search_vector_scored(root, query_embedding, limit)
        .await?
        .into_iter()
        .map(|(e, _)| e)
        .collect())
}

/// `search_vector` with each hit's cosine similarity, for the write-side
/// novelty gate (`evolve`), which routes on the score itself.
pub async fn search_vector_scored(
    root: &str,
    query_embedding: &[f32],
    limit: usize,
) -> Result<Vec<(MemoryEntry, f32)>, String> {
    search_vector_scored_at(root, query_embedding, limit, None).await
}

/// `search_vector_scored` over the facts true at `as_of` (now, for `None`).
pub async fn search_vector_scored_at(
    root: &str,
    query_embedding: &[f32],
    limit: usize,
    as_of: Option<u64>,
) -> Result<Vec<(MemoryEntry, f32)>, String> {
    let root = root.to_string();
    let query_embedding = query_embedding.to_vec();
    let current_model = vivianne_ai::ai::embedding::embedding_model().to_string();
    let valid = valid_clause("", as_of);
    let valid_m = valid_clause("m", as_of);
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            if let Some(hits) = knn(
                conn,
                &current_model,
                &query_embedding,
                limit,
                &valid_m,
                VEC_INDEX_MIN_ROWS,
            ) {
                return Ok(hits);
            }
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT id, key, text, kind, session_id, created_at, embedding,
                            confidence, access_count, last_accessed_at, embedding_model
                     FROM memories WHERE embedding IS NOT NULL
                       AND (embedding_model IS NULL OR embedding_model = ?1)
                       AND {valid}"
                ))
                .map_err(|e| format!("failed to prepare vector query: {e}"))?;
            let mut scored: Vec<(f32, MemoryEntry)> = stmt
                .query_map(params![current_model], |row| {
                    let entry = row_to_entry(row)?;
                    let blob: Vec<u8> = row.get("embedding")?;
                    Ok((entry, blob))
                })
                .map_err(|e| format!("vector search failed: {e}"))?
                .filter_map(|r| r.ok())
                .map(|(entry, blob)| {
                    let emb = decode_embedding(&blob);
                    let score = cosine(&query_embedding, &emb);
                    (score, entry)
                })
                .collect();
            scored.sort_by(|a, b| b.0.total_cmp(&a.0));
            Ok(scored
                .into_iter()
                .take(limit)
                .map(|(s, e)| (e, s))
                .collect())
        })
    })
    .await
    .map_err(|e| format!("vector task panicked: {e}"))?
}

/// Bump `access_count` and set `last_accessed_at` to now for a memory entry
/// that was just surfaced via recall. Used by the dynamic gate's final step
/// so frequently-accessed memories get the logarithmic access boost that
/// partially offsets their confidence decay.
pub async fn touch_entry(root: &str, id: &str) -> Result<(), String> {
    let root = root.to_string();
    let id = id.to_string();
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.execute(
                "UPDATE memories SET access_count = access_count + 1, last_accessed_at = ?1, updated_at = ?1 WHERE id = ?2",
                params![now_ms as i64, id],
            )
            .map_err(|e| format!("failed to touch entry: {e}"))?;
            Ok(())
        })
    })
    .await
    .map_err(|e| format!("touch task panicked: {e}"))?
}

/// Touch many entries in one pass. The recall path can surface up to
/// MAX_RECALL_HITS direct matches plus cascade entries per call — one
/// statement per store beats one UPDATE per entry.
pub async fn touch_entries(root: &str, ids: &[String]) -> Result<(), String> {
    if ids.is_empty() {
        return Ok(());
    }
    let root = root.to_string();
    let ids = ids.to_vec();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0) as i64;
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            let placeholders: Vec<String> = (0..ids.len()).map(|i| format!("?{}", i + 2)).collect();
            let sql = format!(
                "UPDATE memories SET access_count = access_count + 1, last_accessed_at = ?1, updated_at = ?1 WHERE id IN ({})",
                placeholders.join(", ")
            );
            let mut params: Vec<&dyn rusqlite::types::ToSql> = vec![&now];
            for id in &ids {
                params.push(id);
            }
            conn.execute(&sql, params.as_slice())
                .map_err(|e| format!("failed to touch entries: {e}"))?;
            Ok(())
        })
    })
    .await
    .map_err(|e| format!("touch task panicked: {e}"))?
}

/// Rewrite one memory in place (a merge or a correction). Its old vector no
/// longer describes it, so the embedding is cleared for re-embedding, and
/// confidence resets: the memory has just been confirmed.
pub async fn update_entry_text(root: &str, id: &str, text: &str) -> Result<(), String> {
    let root = root.to_string();
    let id = id.to_string();
    let text = text.to_string();
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.execute(
                "UPDATE memories SET text = ?1, embedding = NULL, embedding_model = NULL, confidence = 1.0, updated_at = ?2 WHERE id = ?3",
                params![text, now_ms, id],
            )
            .map_err(|e| format!("failed to update memory: {e}"))?;
            Ok(())
        })
    })
    .await
    .map_err(|e| format!("update task panicked: {e}"))?
}

/// Close a fact: it stopped being true at `at` (ms). It stays on record —
/// recall skips it, and a recall "as of" an earlier time still finds it.
pub async fn invalidate_entry(root: &str, id: &str, at: u64) -> Result<(), String> {
    let root = root.to_string();
    let id = id.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.execute(
                "UPDATE memories SET invalid_at = ?1, updated_at = ?1 WHERE id = ?2 AND invalid_at IS NULL",
                params![at as i64, id],
            )
            .map_err(|e| format!("failed to invalidate memory: {e}"))?;
            Ok(())
        })
    })
    .await
    .map_err(|e| format!("invalidate task panicked: {e}"))?
}

/// Remove one memory by id, with its edges.
pub async fn delete_entry(root: &str, id: &str) -> Result<(), String> {
    let root = root.to_string();
    let id = id.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.execute("DELETE FROM memories WHERE id = ?1", params![id])
                .map_err(|e| format!("failed to delete memory: {e}"))?;
            let _ = conn.execute(
                "DELETE FROM memory_edges WHERE source = ?1 OR target = ?1",
                params![id],
            );
            Ok(())
        })
    })
    .await
    .map_err(|e| format!("delete task panicked: {e}"))?
}

/// How many memories the project holds, for the density-adaptive gate.
pub async fn entry_count(root: &str) -> Result<i64, String> {
    let root = root.to_string();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            conn.query_row(
                &format!("SELECT COUNT(*) FROM memories WHERE {LIVE}"),
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
        })
    })
    .await
    .map_err(|e| format!("count task panicked: {e}"))?
}

pub async fn update_embedding(
    root: &str,
    id: &str,
    embedding: &[f32],
    model: &str,
) -> Result<(), String> {
    let root = root.to_string();
    let id = id.to_string();
    let model = model.to_string();
    let blob = encode_embedding(embedding);
    let dim = embedding.len();
    tokio::task::spawn_blocking(move || {
        with_conn(&root, |conn| {
            // First vector from this model: build its index (its triggers
            // then pick up this row and every later one).
            if let Err(e) = ensure_vec_index(conn, &model, dim) {
                log::warn!("[memory_store] vector index unavailable, scans instead: {e}");
            }
            conn.execute(
                "UPDATE memories SET embedding = ?1, embedding_model = ?2 WHERE id = ?3",
                params![blob, model, id],
            )
            .map_err(|e| format!("failed to update embedding: {e}"))?;
            Ok(())
        })
    })
    .await
    .map_err(|e| format!("embed-update task panicked: {e}"))?
}
