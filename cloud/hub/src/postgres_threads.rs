//! Synced conversations on Postgres: the table `cloud/supabase/migrations/0014_threads.sql` makes. A child of
//! `postgres`, so it uses that module's one connection.

use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

use super::Postgres;
use crate::backend::unavailable;
use crate::threads::{Kept, Threads};

fn int(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn natural(row: &tokio_postgres::Row, at: usize) -> u64 {
    u64::try_from(row.get::<_, i64>(at)).unwrap_or(0)
}

fn kept(row: &tokio_postgres::Row) -> Kept {
    Kept {
        id: row.get(0),
        rev: natural(row, 1),
        title: String::from_utf8_lossy(row.get(2)).into_owned(),
        updated_at: natural(row, 3),
        deleted: row.get(4),
        body: row.get(5),
    }
}

impl Threads for Postgres {
    fn threads_of(&self, member: &UserId) -> Stored<Vec<Kept>> {
        self.with(async |c| {
            let sql = "SELECT id, rev, title, updated_at, deleted, ''::bytea FROM hub_threads \
                       WHERE member = $1 ORDER BY updated_at DESC";
            let rows = c.query(sql, &[&member.0]).await.map_err(unavailable)?;
            Ok(rows.iter().map(kept).collect())
        })
    }

    fn thread_of(&self, member: &UserId, id: &str) -> Stored<Option<Kept>> {
        self.with(async |c| {
            let sql = "SELECT id, rev, title, updated_at, deleted, body FROM hub_threads \
                       WHERE member = $1 AND id = $2";
            let row = c
                .query_opt(sql, &[&member.0, &id])
                .await
                .map_err(unavailable)?;
            Ok(row.as_ref().map(kept))
        })
    }

    fn thread_use(&self, member: &UserId) -> Stored<(u64, u64)> {
        self.with(async |c| {
            let sql = "SELECT COUNT(*), COALESCE(SUM(octet_length(body)), 0)::bigint FROM hub_threads \
                       WHERE member = $1 AND NOT deleted";
            let row = c.query_one(sql, &[&member.0]).await.map_err(unavailable)?;
            Ok((natural(&row, 0), natural(&row, 1)))
        })
    }

    fn put_thread(&self, member: &UserId, base: u64, t: &Kept) -> Stored<bool> {
        self.with(async |c| {
            let (title, body) = (t.title.as_bytes(), t.body.as_slice());
            let at = int(t.updated_at);
            let changed = if base == 0 {
                let sql = "INSERT INTO hub_threads (member, id, rev, title, updated_at, body) \
                           VALUES ($1, $2, 1, $3, $4, $5) ON CONFLICT DO NOTHING";
                c.execute(sql, &[&member.0, &t.id, &title, &at, &body]).await
            } else {
                let sql = "UPDATE hub_threads SET rev = rev + 1, title = $4, updated_at = $5, body = $6 \
                           WHERE member = $1 AND id = $2 AND rev = $3 AND NOT deleted";
                c.execute(sql, &[&member.0, &t.id, &int(base), &title, &at, &body])
                    .await
            };
            Ok(changed.map_err(unavailable)? == 1)
        })
    }

    fn delete_thread(&self, member: &UserId, id: &str, now: u64) -> Stored<bool> {
        self.with(async |c| {
            let sql = "UPDATE hub_threads SET rev = rev + 1, title = ''::bytea, body = ''::bytea, deleted = true, \
                       updated_at = $3 WHERE member = $1 AND id = $2";
            let changed = c.execute(sql, &[&member.0, &id, &int(now)]).await;
            Ok(changed.map_err(unavailable)? == 1)
        })
    }
}
