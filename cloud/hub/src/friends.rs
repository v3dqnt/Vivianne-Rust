//! Friends: one person asks, the other accepts, and then each sees the other. One link per pair, whoever asked. A
//! link is found and named by handle (`showcase`), never by sign-in id. On SQLite here (schema 8); on Postgres in
//! `postgres_friends.rs` (`cloud/supabase/migrations/0011_friends.sql`).

use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

/// The most requests one person may have waiting on others at once.
pub const MOST_ASKED: usize = 50;
/// The most friends one person may have.
pub const MOST_FRIENDS: usize = 1000;

/// A link as one of its two people sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The other person.
    pub other: UserId,
    /// This person asked, and the other has not answered yet. Meaningless once `friends`.
    pub asked: bool,
    pub friends: bool,
    /// When it was asked, or accepted if it was. Milliseconds since 1970.
    pub at: u64,
}

pub trait Friends {
    /// Every link `user` is in: friends, and requests either way.
    fn links_of(&self, user: &UserId) -> Stored<Vec<Link>>;
    /// The link between `user` and `other`, as `user` sees it.
    fn link_between(&self, user: &UserId, other: &UserId) -> Stored<Option<Link>>;
    /// Keeps a waiting request from `from` to `to`. The caller has made sure there is no link between them.
    fn ask_friend(&self, from: &UserId, to: &UserId, now: u64) -> Stored<()>;
    /// Makes the request `asker` sent `answerer` a friendship.
    fn accept_friend(&self, asker: &UserId, answerer: &UserId, now: u64) -> Stored<()>;
    /// Takes away the link between the two, whichever asked: declining, withdrawing and unfriending are all this.
    fn drop_friend(&self, a: &UserId, b: &UserId) -> Stored<()>;
}

/// What asking `other` comes to, given the link already between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// A new request.
    Send,
    /// They had asked first: asking back accepts.
    Accept,
    /// Already friends, or already asked: nothing changes.
    Already,
}

#[must_use]
pub fn ask(existing: Option<&Link>) -> Ask {
    match existing {
        None => Ask::Send,
        Some(link) if !link.friends && !link.asked => Ask::Accept,
        Some(_) => Ask::Already,
    }
}

#[cfg(feature = "sqlite")]
mod on_sqlite {
    use rusqlite::{OptionalExtension, params};
    use vivianne_projects::model::UserId;
    use vivianne_projects::store::Stored;

    use super::{Friends, Link};
    use crate::backend::unavailable;
    use crate::sqlite::Database;

    fn int(n: u64) -> i64 {
        i64::try_from(n).unwrap_or(i64::MAX)
    }

    fn link(me: &str, asker: String, answerer: String, friends: bool, at: i64) -> Link {
        let mine = asker == me;
        Link {
            other: UserId(if mine { answerer } else { asker }),
            asked: mine,
            friends,
            at: u64::try_from(at).unwrap_or(0),
        }
    }

    impl Friends for Database {
        fn links_of(&self, user: &UserId) -> Stored<Vec<Link>> {
            let c = self.connection();
            let mut statement = c
                .prepare(
                    "SELECT asker, answerer, friends, at FROM friends WHERE asker = ?1 OR answerer = ?1 \
                     ORDER BY at DESC",
                )
                .map_err(unavailable)?;
            let rows = statement
                .query_map([&user.0], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })
                .map_err(unavailable)?;
            let mut found = Vec::new();
            for row in rows {
                let (asker, answerer, friends, at) = row.map_err(unavailable)?;
                found.push(link(&user.0, asker, answerer, friends, at));
            }
            Ok(found)
        }

        fn link_between(&self, user: &UserId, other: &UserId) -> Stored<Option<Link>> {
            let row: Option<(String, String, bool, i64)> = self
                .connection()
                .query_row(
                    "SELECT asker, answerer, friends, at FROM friends \
                     WHERE (asker = ?1 AND answerer = ?2) OR (asker = ?2 AND answerer = ?1)",
                    [&user.0, &other.0],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()
                .map_err(unavailable)?;
            Ok(row
                .map(|(asker, answerer, friends, at)| link(&user.0, asker, answerer, friends, at)))
        }

        fn ask_friend(&self, from: &UserId, to: &UserId, now: u64) -> Stored<()> {
            self.connection()
                .execute(
                    "INSERT OR IGNORE INTO friends (asker, answerer, friends, at) VALUES (?1, ?2, 0, ?3)",
                    params![from.0, to.0, int(now)],
                )
                .map(drop)
                .map_err(unavailable)
        }

        fn accept_friend(&self, asker: &UserId, answerer: &UserId, now: u64) -> Stored<()> {
            self.connection()
                .execute(
                    "UPDATE friends SET friends = 1, at = ?3 WHERE asker = ?1 AND answerer = ?2",
                    params![asker.0, answerer.0, int(now)],
                )
                .map(drop)
                .map_err(unavailable)
        }

        fn drop_friend(&self, a: &UserId, b: &UserId) -> Stored<()> {
            self.connection()
                .execute(
                    "DELETE FROM friends WHERE (asker = ?1 AND answerer = ?2) OR (asker = ?2 AND answerer = ?1)",
                    [&a.0, &b.0],
                )
                .map(drop)
                .map_err(unavailable)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(asked: bool, friends: bool) -> Link {
        Link {
            other: UserId::from("b"),
            asked,
            friends,
            at: 1,
        }
    }

    #[test]
    fn asking_sends_accepts_a_request_waiting_on_you_and_changes_nothing_else() {
        assert_eq!(ask(None), Ask::Send);
        assert_eq!(ask(Some(&link(false, false))), Ask::Accept);
        assert_eq!(ask(Some(&link(true, false))), Ask::Already);
        assert_eq!(ask(Some(&link(true, true))), Ask::Already);
        assert_eq!(ask(Some(&link(false, true))), Ask::Already);
    }
}
