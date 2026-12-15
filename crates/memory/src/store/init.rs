//! Part of `store.rs`.

use super::{
    Connection, DB_CACHE, ENTRY_COLS_M, ExtensionInit, HashMap, MAX_OPEN_STORES, MemoryEntry,
    Mutex, OptionalExtension, Path, PathBuf, USER_ROOT, VEC_MAX_K, params,
};

#[allow(unsafe_code)]
pub(super) fn register_vec_extension() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        // Every connection opened after this has `vec0` and the `vec_*`
        // functions, like a built-in.
        let init = std::mem::transmute::<*const (), ExtensionInit>(
            sqlite_vec::sqlite3_vec_init as *const (),
        );
        rusqlite::ffi::sqlite3_auto_extension(Some(init));
    });
}

/// Gracefully add a column to the memories table if it doesn't already
/// exist. SQLite doesn't support `ALTER TABLE ... ADD COLUMN IF NOT EXISTS`,
/// so we check `PRAGMA table_info` first, then run ALTER TABLE only when
/// the column is missing. Columndef must be the full SQL fragment after
/// the column name, e.g. `"REAL NOT NULL DEFAULT 1.0"`.
pub(super) fn ensure_column(
    conn: &Connection,
    column_name: &str,
    columndef: &str,
) -> Result<(), String> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('memories') WHERE name = ?1",
            params![column_name],
            |r| r.get(0),
        )
        .map_err(|e| format!("failed to check schema: {e}"))?;
    if count == 0 {
        let sql = format!("ALTER TABLE memories ADD COLUMN {column_name} {columndef}");
        conn.execute(&sql, [])
            .map_err(|e| format!("failed to add column {column_name}: {e}"))?;
        log::info!("[memory_store] migrated: added column {column_name}");
    }
    Ok(())
}

/// Execute `f` with a cached (or freshly opened) SQLite connection for
/// `root`. The connection is kept alive between calls, so schema init,
/// page cache warmth, and WAL state survive across operations.
pub(crate) fn with_conn<T>(
    root: &str,
    f: impl FnOnce(&Connection) -> Result<T, String>,
) -> Result<T, String> {
    let cache = DB_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache
        .lock()
        .map_err(|_| "DB cache lock poisoned".to_string())?;

    if let Some(conn) = guard.get(root).filter(|c| c.is_autocommit()) {
        return f(conn);
    }
    guard.remove(root);

    let conn = open_and_init_uncached(root)?;
    let result = f(&conn);
    if result.is_ok() {
        if guard.len() >= MAX_OPEN_STORES {
            if let Some(k) = guard.keys().find(|k| k.as_str() != USER_ROOT).cloned() {
                guard.remove(&k);
            }
        }
        guard.insert(root.to_string(), conn);
    }
    result
}

/// Lets go of a store's open connection, so its folder can be removed.
pub(crate) fn close(root: &str) {
    if let Some(cache) = DB_CACHE.get() {
        cache.lock().unwrap_or_else(|e| e.into_inner()).remove(root);
    }
}

/// Where a store lives: a project's (kept in `~/.viv/projects/<key>/memory`, see [`crate::paths::project_memory_dir`]),
/// or the user's own.
pub(crate) fn memory_dir(root: &str) -> PathBuf {
    // Tests never read or write the real user's memory.
    #[cfg(test)]
    if root == USER_ROOT {
        return std::env::temp_dir()
            .join(format!("viv-memory-tests-{}", std::process::id()))
            .join("user-memory");
    }
    if root == USER_ROOT {
        return vivianne_ai::paths::viv_home_path(&["user-memory"]);
    }
    // Worked out once per project folder: it canonicalizes and hashes the path.
    static PLACES: std::sync::LazyLock<
        std::sync::Mutex<std::collections::HashMap<String, PathBuf>>,
    > = std::sync::LazyLock::new(Default::default);
    if let Some(dir) = PLACES.lock().unwrap_or_else(|e| e.into_inner()).get(root) {
        return dir.clone();
    }
    // Tests keep a project's memory in their own folder too, and never read the real trust list.
    #[cfg(test)]
    let dir = crate::paths::project_memory_dir_in(
        &std::env::temp_dir()
            .join(format!("viv-memory-tests-{}", std::process::id()))
            .join("projects"),
        Path::new(root),
        &|_| false,
    );
    #[cfg(not(test))]
    let dir = crate::paths::project_memory_dir(Path::new(root));
    PLACES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(root.to_owned(), dir.clone());
    dir
}

pub(super) fn db_path(root: &str) -> PathBuf {
    memory_dir(root).join("memory.db")
}

pub(super) fn entries_jsonl_path(root: &str) -> PathBuf {
    memory_dir(root).join("entries.jsonl")
}

/// The schema version this build writes. 2: entities, two times, observations and pages (all additive).
pub(super) const SCHEMA_VERSION: i64 = 2;

/// Before the first open by a build that changes the schema, keep a consistent copy of an existing store next to it
/// (`memory.db.before-v2`). The changes are only additions, so nothing is expected to go wrong; this is for the day one does. Never fails the open.
pub(super) fn backup_before_upgrade(conn: &Connection, dir: &std::path::Path) {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap_or(0);
    let has_data: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'memories'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    if version >= SCHEMA_VERSION || !has_data {
        return;
    }
    let target = dir.join(format!("memory.db.before-v{SCHEMA_VERSION}"));
    if target.exists() {
        return;
    }
    let path = target.to_string_lossy().replace('\'', "''");
    if let Err(e) = conn.execute_batch(&format!("VACUUM INTO '{path}'")) {
        log::warn!("[memory_store] could not back up the store before upgrading it: {e}");
    }
}

pub(super) fn open_and_init_uncached(root: &str) -> Result<Connection, String> {
    let dir = memory_dir(root);
    std::fs::create_dir_all(&dir).map_err(|e| format!("failed to create memory dir: {e}"))?;
    register_vec_extension();
    let conn =
        Connection::open(db_path(root)).map_err(|e| format!("failed to open memory db: {e}"))?;
    // INSERT OR REPLACE deletes the old row; without this its delete
    // triggers never fire and the FTS and vector indexes keep stale rows.
    conn.execute_batch("PRAGMA recursive_triggers = ON;")
        .map_err(|e| format!("failed to set pragmas: {e}"))?;
    backup_before_upgrade(&conn, &dir);
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS memories (
            id TEXT PRIMARY KEY,
            key TEXT NOT NULL,
            text TEXT NOT NULL,
            kind TEXT NOT NULL,
            scene_name TEXT,
            embedding BLOB,
            embedding_model TEXT,
            session_id TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS memories_fts USING fts5(
            text, content='memories', content_rowid='rowid'
        );
        CREATE TRIGGER IF NOT EXISTS memories_ai AFTER INSERT ON memories BEGIN
            INSERT INTO memories_fts(rowid, text) VALUES (new.rowid, new.text);
        END;
        CREATE TRIGGER IF NOT EXISTS memories_ad AFTER DELETE ON memories BEGIN
            INSERT INTO memories_fts(memories_fts, rowid, text) VALUES('delete', old.rowid, old.text);
        END;
        CREATE TRIGGER IF NOT EXISTS memories_au AFTER UPDATE ON memories BEGIN
            INSERT INTO memories_fts(memories_fts, rowid, text) VALUES('delete', old.rowid, old.text);
            INSERT INTO memories_fts(rowid, text) VALUES (new.rowid, new.text);
        END;
        ",
    )
    .map_err(|e| format!("failed to init memory schema: {e}"))?;

    // Memory edges table for graph traversal. Stored standalone (not a column
    // on memories) so edges can be created/queried independently.
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS memory_edges (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            source TEXT NOT NULL,
            target TEXT NOT NULL,
            kind TEXT NOT NULL,
            kind_json TEXT,
            created_at INTEGER NOT NULL,
            UNIQUE(source, target, kind)
        );
        CREATE INDEX IF NOT EXISTS idx_memory_edges_source ON memory_edges(source);
        CREATE INDEX IF NOT EXISTS idx_memory_edges_target ON memory_edges(target);
        ",
    )
    .map_err(|e| format!("failed to init memory_edges schema: {e}"))?;

    // Graceful schema migration: add columns that may not exist in databases
    // created before this schema version. Each ALTER TABLE is a no-op when
    // the column already exists (checked via PRAGMA table_info).
    let _ = ensure_column(&conn, "confidence", "REAL NOT NULL DEFAULT 1.0");
    let _ = ensure_column(&conn, "access_count", "INTEGER NOT NULL DEFAULT 0");
    let _ = ensure_column(&conn, "last_accessed_at", "INTEGER NOT NULL DEFAULT 0");
    let _ = ensure_column(&conn, "embedding_model", "TEXT");
    // Bi-temporal validity (Zep/Graphiti): a fact that stops being true is
    // closed, not deleted — `invalid_at` set — so "what's true now" and "what
    // did I believe in March" are both answerable. `created_at` is when it was
    // recorded; `valid_at` is when it became true (0: when recorded).
    let _ = ensure_column(&conn, "valid_at", "INTEGER NOT NULL DEFAULT 0");
    let _ = ensure_column(&conn, "invalid_at", "INTEGER");
    // Archived: still true, but unused for so long that recall stops
    // offering it (sleep-time forgetting). Kept, so "as of" still finds it.
    let _ = ensure_column(&conn, "archived_at", "INTEGER");
    // When the fact happened, as opposed to when it was learned (`created_at`), and whether it is the agent's own experience (`self`) or about
    // the world. Both come from extraction and are optional.
    let _ = ensure_column(&conn, "occurred_at", "INTEGER");
    let _ = ensure_column(&conn, "perspective", "TEXT");
    super::super::entities::init(&conn)?;
    // An observation whose evidence has since been corrected or archived (see `observations`).
    let _ = ensure_column(&conn, "stale", "INTEGER NOT NULL DEFAULT 0");
    super::super::observations::init(&conn)?;
    super::super::pages::init(&conn)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS memory_vec_indexes (model TEXT PRIMARY KEY, dim INTEGER NOT NULL);",
    )
    .map_err(|e| format!("failed to init vector index schema: {e}"))?;

    // v1: replaced rows used to leave stale keyword-index entries behind
    // (see the pragma above); rebuild it from the table once.
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap_or(0);
    if version < 1 {
        let _ = conn.execute_batch(
            "INSERT INTO memories_fts(memories_fts) VALUES('rebuild'); PRAGMA user_version = 1;",
        );
    }
    if version < SCHEMA_VERSION {
        let _ = conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"));
    }

    migrate_from_jsonl(&conn, root)?;
    Ok(conn)
}

pub(super) fn vec_index_name(model: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in model.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("memories_vec_{h:016x}")
}

/// The dimension of `model`'s vector index, if it has one.
pub(super) fn vec_index_dim(conn: &Connection, model: &str) -> Option<usize> {
    conn.query_row(
        "SELECT dim FROM memory_vec_indexes WHERE model = ?1",
        params![model],
        |r| r.get::<_, i64>(0),
    )
    .optional()
    .ok()
    .flatten()
    .map(|d| d as usize)
}

/// Make sure `model` has a vector index of `dim`: created on first use with
/// the triggers that keep it in step with `memories`, then filled from the
/// rows already embedded. Errors when an index of another dimension exists.
pub(super) fn ensure_vec_index(conn: &Connection, model: &str, dim: usize) -> Result<(), String> {
    match vec_index_dim(conn, model) {
        Some(d) if d == dim => return Ok(()),
        Some(d) => return Err(format!("{model} is indexed at {d} dimensions, not {dim}")),
        None => {}
    }
    if dim == 0 {
        return Err("empty vector".into());
    }
    let name = vec_index_name(model);
    let m = model.replace('\'', "''");
    let bytes = dim * 4;
    let only_this_model =
        format!("new.embedding_model = '{m}' AND length(new.embedding) = {bytes}");
    conn.execute_batch(&format!(
        "BEGIN;
         CREATE VIRTUAL TABLE IF NOT EXISTS {name} USING vec0(embedding float[{dim}] distance_metric=cosine);
         CREATE TRIGGER IF NOT EXISTS {name}_ai AFTER INSERT ON memories BEGIN
             INSERT INTO {name}(rowid, embedding) SELECT new.rowid, new.embedding WHERE {only_this_model};
         END;
         CREATE TRIGGER IF NOT EXISTS {name}_ad AFTER DELETE ON memories BEGIN
             DELETE FROM {name} WHERE rowid = old.rowid;
         END;
         CREATE TRIGGER IF NOT EXISTS {name}_au AFTER UPDATE OF embedding, embedding_model ON memories BEGIN
             DELETE FROM {name} WHERE rowid = old.rowid;
             INSERT INTO {name}(rowid, embedding) SELECT new.rowid, new.embedding WHERE {only_this_model};
         END;
         INSERT INTO {name}(rowid, embedding)
             SELECT rowid, embedding FROM memories WHERE embedding_model = '{m}' AND length(embedding) = {bytes};
         INSERT INTO memory_vec_indexes(model, dim) VALUES ('{m}', {dim});
         COMMIT;"
    ))
    .map_err(|e| {
        let _ = conn.execute_batch("ROLLBACK;");
        format!("failed to build the vector index: {e}")
    })
}

/// Nearest live neighbours of `query` from `model`'s vector index, best
/// first, with cosine similarity. `None` when the index can't answer (none
/// yet, too small to be worth it, or too few live hits within its `k` cap),
/// so the caller scans instead.
pub(super) fn knn(
    conn: &Connection,
    model: &str,
    query: &[f32],
    limit: usize,
    valid: &str,
    min_rows: i64,
) -> Option<Vec<(MemoryEntry, f32)>> {
    if vec_index_dim(conn, model)? != query.len() {
        return None;
    }
    let name = vec_index_name(model);
    let total: i64 = conn
        .query_row(&format!("SELECT COUNT(*) FROM {name}"), [], |r| r.get(0))
        .ok()?;
    if total < min_rows || total == 0 {
        return None;
    }
    let blob = encode_embedding(query);
    // Closed and archived facts stay in the index, so ask for more than
    // `limit` and widen until enough live ones come back.
    let mut k = (limit as i64 * 4 + 32).min(VEC_MAX_K);
    loop {
        let k_eff = k.min(total);
        let mut stmt = conn
            .prepare(&format!(
                "SELECT {ENTRY_COLS_M}, v.distance
                 FROM (SELECT rowid, distance FROM {name} WHERE embedding MATCH ?1 AND k = ?2) v
                 JOIN memories m ON m.rowid = v.rowid
                 WHERE m.embedding_model = ?3 AND {valid}
                 ORDER BY v.distance LIMIT ?4"
            ))
            .ok()?;
        let hits: Vec<(MemoryEntry, f32)> = stmt
            .query_map(params![blob, k_eff, model, limit as i64], |row| {
                Ok((
                    row_to_entry(row)?,
                    1.0 - row.get::<_, f64>("distance")? as f32,
                ))
            })
            .ok()?
            .filter_map(|r| r.ok())
            .collect();
        if hits.len() >= limit || k_eff >= total {
            return Some(hits);
        }
        if k >= VEC_MAX_K {
            return None;
        }
        k = (k * 4).min(VEC_MAX_K);
    }
}

/// One-time migration: if `entries.jsonl` exists and the `memories` table is
/// still empty, copy every entry across. Never deletes the JSONL file — it's
/// a cheap safety net, not a live sync (once `memories` has rows, this is a
/// no-op forever).
pub(super) fn migrate_from_jsonl(conn: &Connection, root: &str) -> Result<(), String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM memories", [], |r| r.get(0))
        .map_err(|e| format!("failed to count memories: {e}"))?;
    if count > 0 {
        return Ok(());
    }
    let path = entries_jsonl_path(root);
    let Ok(content) = std::fs::read_to_string(&path) else {
        return Ok(());
    };
    let entries: Vec<MemoryEntry> = content
        .lines()
        .filter_map(|line| serde_json::from_str::<MemoryEntry>(line).ok())
        .collect();
    if entries.is_empty() {
        return Ok(());
    }
    for e in &entries {
        conn.execute(
            "INSERT OR IGNORE INTO memories (id, key, text, kind, scene_name, embedding, embedding_model, session_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, NULL, NULL, NULL, ?5, ?6, ?6)",
            params![e.id, e.key, e.text, e.kind, e.session_id, e.created_at as i64],
        )
        .map_err(|e| format!("failed to migrate entry: {e}"))?;
    }
    Ok(())
}

/// The SQL condition for "true at `as_of`" (or true now, for `None`), on the
/// `memories` table aliased as `alias`.
pub(super) fn valid_clause(alias: &str, as_of: Option<u64>) -> String {
    let a = if alias.is_empty() {
        String::new()
    } else {
        format!("{alias}.")
    };
    match as_of {
        None => format!("{a}invalid_at IS NULL AND {a}archived_at IS NULL"),
        Some(t) => format!(
            "(CASE WHEN {a}valid_at > 0 THEN {a}valid_at ELSE {a}created_at END) <= {t} AND ({a}invalid_at IS NULL OR {a}invalid_at > {t})"
        ),
    }
}

pub(super) fn row_to_entry(row: &rusqlite::Row) -> rusqlite::Result<MemoryEntry> {
    Ok(MemoryEntry {
        id: row.get("id")?,
        key: row.get("key")?,
        text: row.get("text")?,
        kind: row.get("kind")?,
        session_id: row.get("session_id")?,
        created_at: row.get::<_, i64>("created_at")? as u64,
        confidence: row.get::<_, f64>("confidence").unwrap_or(1.0) as f32,
        access_count: row.get::<_, i64>("access_count").unwrap_or(0) as u32,
        last_accessed_at: row.get::<_, i64>("last_accessed_at").unwrap_or(0) as u64,
        embedding_model: row
            .get::<_, Option<String>>("embedding_model")
            .unwrap_or(None),
        user_wide: false,
    })
}

/// Words too common to say what a query is about.
pub(super) const STOPWORDS: &[&str] = &[
    "a", "about", "after", "again", "all", "am", "an", "and", "any", "are", "as", "at", "be",
    "been", "before", "being", "but", "by", "can", "could", "did", "do", "does", "doing", "for",
    "from", "had", "has", "have", "having", "he", "her", "here", "him", "his", "how", "i", "if",
    "in", "into", "is", "it", "its", "just", "me", "my", "of", "on", "or", "our", "she", "should",
    "so", "some", "than", "that", "the", "their", "them", "then", "there", "these", "they", "this",
    "those", "to", "too", "up", "us", "very", "was", "we", "were", "what", "when", "where",
    "which", "while", "who", "whom", "why", "will", "with", "would", "you", "your",
];

/// Build an FTS5 MATCH query from free text: strip punctuation per word,
/// drop stopwords, quote each token, OR-join, and let BM25 rank by how many
/// (and how rare) of the words a memory shares. Quoting avoids FTS5 syntax
/// errors on tokens containing reserved characters. AND-joining, as this
/// once did, required every word of the query in one memory — a question
/// in plain words almost never matched (LongMemEval: 1% of questions).
pub(super) fn build_fts_query(text: &str) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|w| !w.is_empty() && !STOPWORDS.contains(&w.as_str()) && seen.insert(w.clone()))
        .map(|w| format!("\"{w}\""))
        .collect();
    if words.is_empty() {
        None
    } else {
        Some(words.join(" OR "))
    }
}

pub(super) fn encode_embedding(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

pub(super) fn decode_embedding(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

pub(super) fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}
