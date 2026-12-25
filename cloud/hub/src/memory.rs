//! A person's memory, kept in their account so that every device has the same one: `life` for the bot, `code` for the
//! coding agents. It is `vivianne_facts`' own store as bytes, opened here for each call. Every read and write names the
//! member, so one account can never reach another's. Only bytes this service wrote are opened; a device sends facts,
//! never a file. On SQLite here (schema 12); on Postgres in `postgres_memory.rs`
//! (`cloud/supabase/migrations/0016_memory.sql`).

use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

/// The largest memory kept, in compressed bytes: what still fits in one reply to a device.
pub const MOST_BYTES: usize = 3 * 1024 * 1024;

/// The two parts of a memory.
#[must_use]
pub fn part(name: &str) -> Option<&'static str> {
    match name {
        "life" => Some("life"),
        "code" => Some("code"),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// Goes up by one with every change. A writer names the one it read.
    pub rev: u64,
    pub body: Vec<u8>,
}

pub trait Memories {
    fn memory_of(&self, member: &UserId, part: &str) -> Stored<Option<Held>>;
    /// The revision alone, for a device that asks whether there is anything new.
    fn memory_rev(&self, member: &UserId, part: &str) -> Stored<u64>;
    /// Writes revision `base + 1` if what is kept is still at `base` (0: nothing is kept). `false`: it was not.
    fn put_memory(
        &self,
        member: &UserId,
        part: &str,
        base: u64,
        body: &[u8],
        now: u64,
    ) -> Stored<bool>;
}

#[cfg(feature = "sqlite")]
mod on_sqlite {
    use rusqlite::{OptionalExtension, params};
    use vivianne_projects::model::UserId;
    use vivianne_projects::store::Stored;

    use super::{Held, Memories};
    use crate::backend::unavailable;
    use crate::sqlite::Database;

    fn int(n: u64) -> i64 {
        i64::try_from(n).unwrap_or(i64::MAX)
    }

    fn natural(n: i64) -> u64 {
        u64::try_from(n).unwrap_or(0)
    }

    impl Memories for Database {
        fn memory_of(&self, member: &UserId, part: &str) -> Stored<Option<Held>> {
            self.connection()
                .query_row(
                    "SELECT rev, body FROM hub_memories WHERE member = ?1 AND part = ?2",
                    params![member.0, part],
                    |r| {
                        Ok(Held {
                            rev: natural(r.get(0)?),
                            body: r.get(1)?,
                        })
                    },
                )
                .optional()
                .map_err(unavailable)
        }

        fn memory_rev(&self, member: &UserId, part: &str) -> Stored<u64> {
            self.connection()
                .query_row(
                    "SELECT rev FROM hub_memories WHERE member = ?1 AND part = ?2",
                    params![member.0, part],
                    |r| r.get(0),
                )
                .optional()
                .map(|rev| rev.map_or(0, natural))
                .map_err(unavailable)
        }

        fn put_memory(
            &self,
            member: &UserId,
            part: &str,
            base: u64,
            body: &[u8],
            now: u64,
        ) -> Stored<bool> {
            let c = self.connection();
            let changed = if base == 0 {
                c.execute(
                    "INSERT INTO hub_memories (member, part, rev, updated_at, body) \
                     VALUES (?1, ?2, 1, ?3, ?4) ON CONFLICT DO NOTHING",
                    params![member.0, part, int(now), body],
                )
            } else {
                c.execute(
                    "UPDATE hub_memories SET rev = rev + 1, updated_at = ?4, body = ?5 \
                     WHERE member = ?1 AND part = ?2 AND rev = ?3",
                    params![member.0, part, int(base), int(now), body],
                )
            };
            Ok(changed.map_err(unavailable)? == 1)
        }
    }
}
