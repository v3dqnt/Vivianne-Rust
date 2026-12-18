//! Friends on Postgres: the table `cloud/supabase/migrations/0011_friends.sql` makes. A child of `postgres`, so it uses that
//! module's one connection.

use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

use super::Postgres;
use crate::backend::unavailable;
use crate::friends::{Friends, Link};

fn int(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn link(me: &str, row: &tokio_postgres::Row) -> Link {
    let asker: String = row.get(0);
    let answerer: String = row.get(1);
    let mine = asker == me;
    Link {
        other: UserId(if mine { answerer } else { asker }),
        asked: mine,
        friends: row.get(2),
        at: u64::try_from(row.get::<_, i64>(3)).unwrap_or(0),
    }
}

impl Friends for Postgres {
    fn links_of(&self, user: &UserId) -> Stored<Vec<Link>> {
        self.with(async |c| {
            let sql = "SELECT asker, answerer, friends, at FROM hub_friends \
                       WHERE asker = $1 OR answerer = $1 ORDER BY at DESC";
            let rows = c.query(sql, &[&user.0]).await.map_err(unavailable)?;
            Ok(rows.iter().map(|r| link(&user.0, r)).collect())
        })
    }

    fn link_between(&self, user: &UserId, other: &UserId) -> Stored<Option<Link>> {
        self.with(async |c| {
            let sql = "SELECT asker, answerer, friends, at FROM hub_friends \
                       WHERE (asker = $1 AND answerer = $2) OR (asker = $2 AND answerer = $1)";
            let row = c
                .query_opt(sql, &[&user.0, &other.0])
                .await
                .map_err(unavailable)?;
            Ok(row.map(|r| link(&user.0, &r)))
        })
    }

    fn ask_friend(&self, from: &UserId, to: &UserId, now: u64) -> Stored<()> {
        let at = int(now);
        self.with(async |c| {
            let sql = "INSERT INTO hub_friends (asker, answerer, friends, at) VALUES ($1, $2, false, $3) \
                       ON CONFLICT DO NOTHING";
            c.execute(sql, &[&from.0, &to.0, &at]).await.map(drop).map_err(unavailable)
        })
    }

    fn accept_friend(&self, asker: &UserId, answerer: &UserId, now: u64) -> Stored<()> {
        let at = int(now);
        self.with(async |c| {
            let sql =
                "UPDATE hub_friends SET friends = true, at = $3 WHERE asker = $1 AND answerer = $2";
            c.execute(sql, &[&asker.0, &answerer.0, &at])
                .await
                .map(drop)
                .map_err(unavailable)
        })
    }

    fn drop_friend(&self, a: &UserId, b: &UserId) -> Stored<()> {
        self.with(async |c| {
            let sql = "DELETE FROM hub_friends WHERE (asker = $1 AND answerer = $2) OR (asker = $2 AND answerer = $1)";
            c.execute(sql, &[&a.0, &b.0]).await.map(drop).map_err(unavailable)
        })
    }
}
