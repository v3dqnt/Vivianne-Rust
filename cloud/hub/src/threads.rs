//! A person's saved conversations, kept so another of their devices can continue them. The body is the app's own
//! bytes, compressed by the app, and is never read here. Every read and write names the member, so one account can never reach another's.
//! On SQLite here (schema 9); on Postgres in `postgres_threads.rs` (`cloud/supabase/migrations/0014_threads.sql`).

use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

/// The largest conversation kept, in compressed bytes.
pub const MOST_BYTES: usize = 2 * 1024 * 1024;
/// The most conversations one person may keep, and the most bytes across them.
pub const MOST_THREADS: u64 = 1000;
pub const MOST_TOTAL: u64 = 20 * 1024 * 1024;

/// An id that is safe as a file name on every device.
#[must_use]
pub fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub id: String,
    /// Goes up by one with every change. A writer names the one it saw.
    pub rev: u64,
    pub title: String,
    pub updated_at: u64,
    /// Deleted: the row stays, with no body, so another device does not put it back.
    pub deleted: bool,
    pub body: Vec<u8>,
}

pub trait Threads {
    /// Every conversation of `member`, deleted ones too, newest first, without bodies.
    fn threads_of(&self, member: &UserId) -> Stored<Vec<Kept>>;
    fn thread_of(&self, member: &UserId, id: &str) -> Stored<Option<Kept>>;
    /// How many are kept and how many bytes they take.
    fn thread_use(&self, member: &UserId) -> Stored<(u64, u64)>;
    /// Writes revision `base + 1` if what is kept is still at `base` (0: nothing is kept). `false`: it was not.
    fn put_thread(&self, member: &UserId, base: u64, thread: &Kept) -> Stored<bool>;
    /// Empties the body and marks it deleted. `false` if there is none.
    fn delete_thread(&self, member: &UserId, id: &str, now: u64) -> Stored<bool>;
}

#[cfg(feature = "sqlite")]
mod on_sqlite {
    use rusqlite::{OptionalExtension, Row, params};
    use vivianne_projects::model::UserId;
    use vivianne_projects::store::Stored;

    use super::{Kept, Threads};
    use crate::backend::unavailable;
    use crate::sqlite::Database;

    fn int(n: u64) -> i64 {
        i64::try_from(n).unwrap_or(i64::MAX)
    }

    fn natural(row: &Row<'_>, at: usize) -> rusqlite::Result<u64> {
        Ok(u64::try_from(row.get::<_, i64>(at)?).unwrap_or(0))
    }

    fn kept(row: &Row<'_>) -> rusqlite::Result<Kept> {
        Ok(Kept {
            id: row.get(0)?,
            rev: natural(row, 1)?,
            title: row.get(2)?,
            updated_at: natural(row, 3)?,
            deleted: row.get(4)?,
            body: row.get(5)?,
        })
    }

    impl Threads for Database {
        fn threads_of(&self, member: &UserId) -> Stored<Vec<Kept>> {
            let c = self.connection();
            let sql = "SELECT id, rev, title, updated_at, deleted, x'' FROM threads \
                       WHERE member = ?1 ORDER BY updated_at DESC";
            let mut statement = c.prepare(sql).map_err(unavailable)?;
            let rows = statement
                .query_map(params![member.0], kept)
                .map_err(unavailable)?;
            rows.collect::<rusqlite::Result<_>>().map_err(unavailable)
        }

        fn thread_of(&self, member: &UserId, id: &str) -> Stored<Option<Kept>> {
            let sql = "SELECT id, rev, title, updated_at, deleted, body FROM threads \
                       WHERE member = ?1 AND id = ?2";
            self.connection()
                .query_row(sql, params![member.0, id], kept)
                .optional()
                .map_err(unavailable)
        }

        fn thread_use(&self, member: &UserId) -> Stored<(u64, u64)> {
            let sql = "SELECT COUNT(*), COALESCE(SUM(LENGTH(body)), 0) FROM threads \
                       WHERE member = ?1 AND deleted = 0";
            self.connection()
                .query_row(sql, params![member.0], |r| {
                    Ok((natural(r, 0)?, natural(r, 1)?))
                })
                .map_err(unavailable)
        }

        fn put_thread(&self, member: &UserId, base: u64, t: &Kept) -> Stored<bool> {
            let c = self.connection();
            let changed = if base == 0 {
                c.execute(
                    "INSERT INTO threads (member, id, rev, title, updated_at, deleted, body) \
                     VALUES (?1, ?2, 1, ?3, ?4, 0, ?5) ON CONFLICT DO NOTHING",
                    params![member.0, t.id, t.title, int(t.updated_at), t.body],
                )
            } else {
                c.execute(
                    "UPDATE threads SET rev = rev + 1, title = ?4, updated_at = ?5, body = ?6 \
                     WHERE member = ?1 AND id = ?2 AND rev = ?3 AND deleted = 0",
                    params![
                        member.0,
                        t.id,
                        int(base),
                        t.title,
                        int(t.updated_at),
                        t.body
                    ],
                )
            };
            Ok(changed.map_err(unavailable)? == 1)
        }

        fn delete_thread(&self, member: &UserId, id: &str, now: u64) -> Stored<bool> {
            let sql = "UPDATE threads SET rev = rev + 1, title = '', body = x'', deleted = 1, updated_at = ?3 \
                       WHERE member = ?1 AND id = ?2";
            let changed = self
                .connection()
                .execute(sql, params![member.0, id, int(now)]);
            Ok(changed.map_err(unavailable)? == 1)
        }
    }
}
