//! What has been done, and what came of it. A small SQLite index says which sessions were processed and in what state
//! (so none is done twice, and a session that grew is done again) and which records exist (so a duplicate is not
//! kept); the records themselves are written in shards of zstd-compressed lines, one JSON record per line, which is
//! what training tools read, and which [`export`] joins into a single file.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};

use super::record::Record;
use crate::pack;

/// The most one shard or export may unpack to.
const MOST: usize = 1024 * 1024 * 1024;

pub fn folder() -> Result<PathBuf, String> {
    Ok(vivianne_ai::paths::viv_agent_dir()?.join("hivemind"))
}

#[allow(missing_debug_implementations)]
pub struct Index {
    db: Connection,
    dir: PathBuf,
}

impl Index {
    /// Opens (and makes) the index in `dir`.
    ///
    /// # Errors
    /// When the folder or database cannot be made.
    pub fn open(dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(dir.join("shards")).map_err(|e| e.to_string())?;
        let db = Connection::open(dir.join("index.db")).map_err(|e| e.to_string())?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS sessions (thread TEXT PRIMARY KEY, fingerprint TEXT NOT NULL, state TEXT NOT NULL, at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS records (digest TEXT PRIMARY KEY, shard TEXT NOT NULL, at INTEGER NOT NULL);",
        )
        .map_err(|e| e.to_string())?;
        Ok(Self {
            db,
            dir: dir.to_owned(),
        })
    }

    /// Whether this session, as it stands, was already looked at.
    #[must_use]
    pub fn seen(&self, thread: &str, fingerprint: &str) -> bool {
        self.db
            .query_row(
                "SELECT 1 FROM sessions WHERE thread = ?1 AND fingerprint = ?2",
                params![thread, fingerprint],
                |_| Ok(()),
            )
            .is_ok()
    }

    /// Notes that the session was looked at, and what came of it (`kept`, or why not).
    ///
    /// # Errors
    /// When the index cannot be written.
    pub fn mark(
        &self,
        thread: &str,
        fingerprint: &str,
        state: &str,
        at: u64,
    ) -> Result<(), String> {
        self.db
            .execute(
                "INSERT INTO sessions (thread, fingerprint, state, at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(thread) DO UPDATE SET fingerprint = ?2, state = ?3, at = ?4",
                params![thread, fingerprint, state, i64::try_from(at).unwrap_or(0)],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// A hash of what the record says, so the same work seen twice is kept once.
    #[allow(clippy::format_collect)]
    fn digest(record: &Record) -> String {
        use sha2::{Digest as _, Sha256};
        let first = record
            .messages
            .iter()
            .find(|m| m.role == "user")
            .map_or("", |m| m.content.as_str());
        let last = record
            .messages
            .iter()
            .rev()
            .find(|m| m.role == "assistant")
            .map_or("", |m| m.content.as_str());
        let hash = Sha256::digest(format!("{first}\u{0}{last}").as_bytes());
        hash[..12].iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Writes the records as one new shard. A record already kept (same request and same answer) is left out. Returns
    /// how many were written.
    ///
    /// # Errors
    /// When the shard or the index cannot be written.
    pub fn keep(&self, records: &[Record], at: u64) -> Result<usize, String> {
        let mut lines = Vec::new();
        let mut digests = Vec::new();
        for record in records {
            let digest = Self::digest(record);
            let known = self
                .db
                .query_row(
                    "SELECT 1 FROM records WHERE digest = ?1",
                    params![digest],
                    |_| Ok(()),
                )
                .is_ok();
            if known || digests.contains(&digest) {
                continue;
            }
            lines.push(serde_json::to_string(record).map_err(|e| e.to_string())?);
            digests.push(digest);
        }
        if lines.is_empty() {
            return Ok(0);
        }
        let name = format!("{at}-{}.jsonl.zst", digests[0]);
        pack::write_file(
            &self.dir.join("shards").join(&name),
            &pack::pack(lines.join("\n").as_bytes())?,
        )?;
        for digest in &digests {
            self.db
                .execute(
                    "INSERT OR IGNORE INTO records (digest, shard, at) VALUES (?1, ?2, ?3)",
                    params![digest, name, i64::try_from(at).unwrap_or(0)],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(digests.len())
    }

    /// How many records are kept, and how many bytes they take on disk.
    #[must_use]
    #[allow(clippy::map_unwrap_or)]
    pub fn totals(&self) -> (u64, u64) {
        let records = self
            .db
            .query_row("SELECT COUNT(*) FROM records", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0);
        let bytes = std::fs::read_dir(self.dir.join("shards"))
            .map(|d| {
                d.filter_map(Result::ok)
                    .filter_map(|e| e.metadata().ok())
                    .map(|m| m.len())
                    .sum()
            })
            .unwrap_or(0);
        (u64::try_from(records).unwrap_or(0), bytes)
    }

    /// Joins every shard into one zstd file of JSON lines at `target`, which the person can train on or send. Returns
    /// how many records it holds.
    ///
    /// # Errors
    /// When a shard is damaged or the file cannot be written.
    pub fn export(&self, target: &Path) -> Result<usize, String> {
        let mut names: Vec<PathBuf> = std::fs::read_dir(self.dir.join("shards"))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "zst"))
            .collect();
        names.sort();
        let mut all = String::new();
        let mut count = 0;
        for path in names {
            let text = pack::unpack(&std::fs::read(&path).map_err(|e| e.to_string())?, MOST)?;
            let text = String::from_utf8(text).map_err(|e| e.to_string())?;
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                all.push_str(line);
                all.push('\n');
                count += 1;
            }
        }
        pack::write_file(target, &pack::pack(all.as_bytes())?)?;
        Ok(count)
    }
}
