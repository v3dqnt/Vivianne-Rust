//! Memories on Postgres: the table `cloud/supabase/migrations/0016_memory.sql` makes. A child of `postgres`, so it uses
//! that module's one connection.

use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

use super::Postgres;
use crate::backend::unavailable;
use crate::memory::{Held, Memories};

fn int(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn natural(row: &tokio_postgres::Row) -> u64 {
    u64::try_from(row.get::<_, i64>(0)).unwrap_or(0)
}

impl Memories for Postgres {
    fn memory_of(&self, member: &UserId, part: &str) -> Stored<Option<Held>> {
        self.with(async |c| {
            let sql = "SELECT rev, body FROM hub_memories WHERE member = $1 AND part = $2";
            let row = c
                .query_opt(sql, &[&member.0, &part])
                .await
                .map_err(unavailable)?;
            Ok(row.map(|row| Held {
                rev: natural(&row),
                body: row.get(1),
            }))
        })
    }

    fn memory_rev(&self, member: &UserId, part: &str) -> Stored<u64> {
        self.with(async |c| {
            let sql = "SELECT rev FROM hub_memories WHERE member = $1 AND part = $2";
            let row = c
                .query_opt(sql, &[&member.0, &part])
                .await
                .map_err(unavailable)?;
            Ok(row.as_ref().map_or(0, natural))
        })
    }

    fn put_memory(
        &self,
        member: &UserId,
        part: &str,
        base: u64,
        body: &[u8],
        now: u64,
    ) -> Stored<bool> {
        self.with(async |c| {
            let at = int(now);
            let changed = if base == 0 {
                let sql = "INSERT INTO hub_memories (member, part, rev, updated_at, body) \
                           VALUES ($1, $2, 1, $3, $4) ON CONFLICT DO NOTHING";
                c.execute(sql, &[&member.0, &part, &at, &body]).await
            } else {
                let sql = "UPDATE hub_memories SET rev = rev + 1, updated_at = $4, body = $5 \
                           WHERE member = $1 AND part = $2 AND rev = $3";
                c.execute(sql, &[&member.0, &part, &int(base), &at, &body])
                    .await
            };
            Ok(changed.map_err(unavailable)? == 1)
        })
    }
}
