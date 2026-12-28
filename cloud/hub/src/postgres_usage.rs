//! Reported usage on Postgres: the table `cloud/supabase/migrations/0013_usage.sql` makes. A child of `postgres`,
//! so it uses that module's one connection.

use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

use super::Postgres;
use crate::backend::unavailable;
use crate::usage::{MOST_KEPT, Row, Usage};

fn int(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn natural(row: &tokio_postgres::Row, at: usize) -> u64 {
    u64::try_from(row.get::<_, i64>(at)).unwrap_or(0)
}

impl Usage for Postgres {
    fn put_usage(&self, member: &UserId, device: &str, rows: &[Row]) -> Stored<bool> {
        self.with(async |c| {
            let tx = c.build_transaction()
                .isolation_level(tokio_postgres::IsolationLevel::ReadCommitted)
                .start()
                .await
                .map_err(unavailable)?;
            // Serialize usage reports for this account across Hub instances.
            tx.query_one("SELECT pg_advisory_xact_lock(hashtext('vivianne.hub_usage'), hashtext($1))", &[&member.0])
                .await
                .map_err(unavailable)?;
            let count = "SELECT COUNT(*) FROM hub_usage WHERE member = $1";
            let before = natural(&tx.query_one(count, &[&member.0]).await.map_err(unavailable)?, 0);
            let sql = "INSERT INTO hub_usage (member, device, day, model, requests, input, output, cache_read, \
                       cache_write, cost_micros, cost_partial) \
                       VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) \
                       ON CONFLICT (member, device, day, model) DO UPDATE SET requests = excluded.requests, \
                       input = excluded.input, output = excluded.output, cache_read = excluded.cache_read, \
                       cache_write = excluded.cache_write, cost_micros = excluded.cost_micros, \
                       cost_partial = excluded.cost_partial";
            for r in rows {
                tx.execute(
                    sql,
                    &[
                        &member.0,
                        &device,
                        &r.day,
                        &r.model,
                        &int(r.requests),
                        &int(r.input),
                        &int(r.output),
                        &int(r.cache_read),
                        &int(r.cache_write),
                        &int(r.cost_micros),
                        &r.cost_partial,
                    ],
                )
                .await
                .map_err(unavailable)?;
            }
            let after = natural(&tx.query_one(count, &[&member.0]).await.map_err(unavailable)?, 0);
            if after > before.max(MOST_KEPT) {
                tx.rollback().await.map_err(unavailable)?;
                return Ok(false);
            }
            tx.commit().await.map_err(unavailable)?;
            Ok(true)
        })
    }

    fn usage_of(&self, member: &UserId) -> Stored<Vec<Row>> {
        self.with(async |c| {
            let sql = "SELECT day, model, SUM(requests)::bigint, SUM(input)::bigint, SUM(output)::bigint, \
                       SUM(cache_read)::bigint, SUM(cache_write)::bigint, SUM(cost_micros)::bigint, \
                       bool_or(cost_partial) FROM hub_usage WHERE member = $1 \
                       GROUP BY day, model ORDER BY day DESC, model";
            let rows = c.query(sql, &[&member.0]).await.map_err(unavailable)?;
            Ok(rows
                .iter()
                .map(|r| Row {
                    day: r.get(0),
                    model: r.get(1),
                    requests: natural(r, 2),
                    input: natural(r, 3),
                    output: natural(r, 4),
                    cache_read: natural(r, 5),
                    cache_write: natural(r, 6),
                    cost_micros: natural(r, 7),
                    cost_partial: r.get(8),
                })
                .collect())
        })
    }
}
