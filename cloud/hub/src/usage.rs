//! What a person's own devices say they used, per day and model. It is for looking at, never for billing: a device
//! can say anything, so what a plan pays for is `metering`'s ledger. On SQLite here (schema 10); on Postgres in
//! `postgres_usage.rs` (`cloud/supabase/migrations/0013_usage.sql`).

use serde::{Deserialize, Serialize};
use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

/// The most rows in one report, and the most kept for one person.
pub const MOST_SENT: usize = 200;
pub const MOST_KEPT: u64 = 20_000;

/// One model's use on one day.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// `YYYY-MM-DD`.
    pub day: String,
    /// `provider/model`.
    pub model: String,
    pub requests: u64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    /// Millionths of a US dollar.
    pub cost_micros: u64,
    /// Some requests had no known price, so the cost is less than the truth.
    pub cost_partial: bool,
}

impl Row {
    #[must_use]
    pub fn plain(&self) -> bool {
        let day = self.day.as_bytes();
        day.len() == 10
            && day.iter().enumerate().all(|(at, b)| {
                if at == 4 || at == 7 {
                    *b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
            && !self.model.is_empty()
            && self.model.len() <= 200
            && !self.model.chars().any(char::is_control)
    }
}

pub trait Usage {
    /// Replaces what `device` said before about each row's day and model, atomically.
    /// Returns false if the report would add rows beyond the account limit.
    fn put_usage(&self, member: &UserId, device: &str, rows: &[Row]) -> Stored<bool>;
    /// Every device's rows added together, newest day first.
    fn usage_of(&self, member: &UserId) -> Stored<Vec<Row>>;
}

#[cfg(feature = "sqlite")]
mod on_sqlite {
    use rusqlite::{TransactionBehavior, params};
    use vivianne_projects::model::UserId;
    use vivianne_projects::store::Stored;

    use super::{MOST_KEPT, Row, Usage};
    use crate::backend::unavailable;
    use crate::sqlite::Database;

    fn int(n: u64) -> i64 {
        i64::try_from(n).unwrap_or(i64::MAX)
    }

    fn natural(row: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<u64> {
        Ok(u64::try_from(row.get::<_, i64>(at)?).unwrap_or(0))
    }

    impl Usage for Database {
        fn put_usage(&self, member: &UserId, device: &str, rows: &[Row]) -> Stored<bool> {
            let mut connection = self.connection();
            let tx = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(unavailable)?;
            let count = "SELECT COUNT(*) FROM usage WHERE member = ?1";
            let before = tx
                .query_row(count, params![member.0], |r| natural(r, 0))
                .map_err(unavailable)?;
            let sql = "INSERT OR REPLACE INTO usage (member, device, day, model, requests, input, output, \
                       cache_read, cache_write, cost_micros, cost_partial) \
                       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)";
            for r in rows {
                tx.execute(
                    sql,
                    params![
                        member.0,
                        device,
                        r.day,
                        r.model,
                        int(r.requests),
                        int(r.input),
                        int(r.output),
                        int(r.cache_read),
                        int(r.cache_write),
                        int(r.cost_micros),
                        r.cost_partial
                    ],
                )
                .map_err(unavailable)?;
            }
            let after = tx
                .query_row(count, params![member.0], |r| natural(r, 0))
                .map_err(unavailable)?;
            if after > before.max(MOST_KEPT) {
                tx.rollback().map_err(unavailable)?;
                return Ok(false);
            }
            tx.commit().map_err(unavailable)?;
            Ok(true)
        }

        fn usage_of(&self, member: &UserId) -> Stored<Vec<Row>> {
            let c = self.connection();
            let sql = "SELECT day, model, SUM(requests), SUM(input), SUM(output), SUM(cache_read), \
                       SUM(cache_write), SUM(cost_micros), MAX(cost_partial) FROM usage WHERE member = ?1 \
                       GROUP BY day, model ORDER BY day DESC, model";
            let mut statement = c.prepare(sql).map_err(unavailable)?;
            let rows = statement
                .query_map(params![member.0], |r| {
                    Ok(Row {
                        day: r.get(0)?,
                        model: r.get(1)?,
                        requests: natural(r, 2)?,
                        input: natural(r, 3)?,
                        output: natural(r, 4)?,
                        cache_read: natural(r, 5)?,
                        cache_write: natural(r, 6)?,
                        cost_micros: natural(r, 7)?,
                        cost_partial: r.get(8)?,
                    })
                })
                .map_err(unavailable)?;
            rows.collect::<rusqlite::Result<_>>().map_err(unavailable)
        }
    }
}
