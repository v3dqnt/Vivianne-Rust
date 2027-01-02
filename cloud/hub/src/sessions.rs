//! Bearer tokens. A token is random bytes from the operating system, shown once; only its SHA-256 is stored, so a
//! copied database signs nobody in. Tokens expire and can be revoked. There are no passwords.

use std::fmt::Write as _;
use vivianne_projects::model::{MAX_NAME, has_controls};

use rand::TryRngCore as _;
use rand::rngs::OsRng;
#[cfg(feature = "sqlite")]
use rusqlite::{OptionalExtension as _, params};
use sha2::{Digest as _, Sha256};
use vivianne_projects::model::UserId;
use vivianne_projects::store::{StoreError, Stored};

use crate::backend::unavailable;
#[cfg(feature = "sqlite")]
use crate::sqlite::Database;

const PREFIX: &str = "vivs_";
pub const MAX_USER: usize = 64;

/// `bytes` random bytes as hex, for tokens and ids. Fails rather than hand out anything guessable.
pub fn random_hex(bytes: usize) -> Stored<String> {
    let mut buffer = vec![0_u8; bytes];
    OsRng.try_fill_bytes(&mut buffer).map_err(unavailable)?;
    Ok(buffer
        .iter()
        .fold(String::with_capacity(bytes * 2), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        }))
}

/// What is stored of a token.
#[must_use]
pub fn token_hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// A new token for `user`, to be shown once; keep only its [`token_hash`].
pub fn new_token(user: &UserId) -> Stored<String> {
    if !valid_user(&user.0) {
        return Err(StoreError::Unavailable);
    }
    Ok(format!("{PREFIX}{}", random_hex(32)?))
}

/// The name to keep from what a person signed in with. One that could pass for something else is not kept: it is
/// only ever shown beside the id, which is what permissions go by.
#[must_use]
pub fn plain_name(name: &str) -> Option<&str> {
    let name = name.trim();
    let plain = (1..=MAX_NAME).contains(&name.chars().count())
        && !name.contains('\n')
        && !has_controls(name);
    plain.then_some(name)
}

/// A user id is what other people type to invite someone, so it is kept to plain characters.
#[must_use]
pub fn valid_user(user: &str) -> bool {
    (1..=MAX_USER).contains(&user.len())
        && user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

#[cfg(feature = "sqlite")]
fn millis(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

#[cfg(feature = "sqlite")]
impl Database {
    /// A new token for `user`, good until `now + lifetime_ms`.
    pub fn issue_token(&self, user: &UserId, now: u64, lifetime_ms: u64) -> Stored<String> {
        let token = new_token(user)?;
        // Expired tokens are of no use to anyone: cleared as a new one is made, so the table does not grow.
        self.connection()
            .execute(
                "DELETE FROM sessions WHERE expires_at <= ?1",
                params![millis(now)],
            )
            .map_err(unavailable)?;
        self.connection()
            .execute(
                "INSERT INTO sessions (hash, user, expires_at) VALUES (?1, ?2, ?3)",
                params![
                    token_hash(&token),
                    user.0,
                    millis(now.saturating_add(lifetime_ms))
                ],
            )
            .map_err(unavailable)?;
        Ok(token)
    }

    /// Whose token this is, if it is known and not expired.
    pub fn user_of(&self, token: &str, now: u64) -> Stored<Option<UserId>> {
        self.connection()
            .query_row(
                "SELECT user FROM sessions WHERE hash = ?1 AND expires_at > ?2",
                params![token_hash(token), millis(now)],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map(|found| found.map(UserId))
            .map_err(unavailable)
    }

    /// Keeps the name a person signed in with, if [`plain_name`] accepts it, and only if they have none yet: a name
    /// they changed themselves is not put back by the next sign-in.
    pub fn set_name(&self, user: &UserId, name: &str) -> Stored<()> {
        let Some(name) = plain_name(name) else {
            return Ok(());
        };
        self.connection()
            .execute(
                "INSERT INTO people (user, name) VALUES (?1, ?2) ON CONFLICT (user) DO NOTHING",
                params![user.0, name],
            )
            .map(|_| ())
            .map_err(unavailable)
    }

    pub fn name_of(&self, user: &UserId) -> Stored<Option<String>> {
        self.connection()
            .query_row("SELECT name FROM people WHERE user = ?1", [&user.0], |r| {
                r.get(0)
            })
            .optional()
            .map_err(unavailable)
    }

    /// This one token stops working.
    pub fn revoke_token(&self, token: &str) -> Stored<()> {
        self.connection()
            .execute(
                "DELETE FROM sessions WHERE hash = ?1",
                params![token_hash(token)],
            )
            .map(|_| ())
            .map_err(unavailable)
    }

    /// Every token of `user` stops working. Returns how many there were.
    pub fn revoke_user(&self, user: &UserId) -> Stored<usize> {
        self.connection()
            .execute("DELETE FROM sessions WHERE user = ?1", [&user.0])
            .map_err(unavailable)
    }
}

#[cfg(feature = "sqlite")]
impl crate::people::People for Database {
    fn person_of(&self, user: &UserId) -> Stored<Option<crate::people::Person>> {
        self.connection()
            .query_row(
                "SELECT name, bio, avatar, banner, updated_at FROM people WHERE user = ?1",
                [&user.0],
                |r| {
                    let name: String = r.get(0)?;
                    Ok(crate::people::Person {
                        name: Some(name).filter(|n| !n.is_empty()),
                        bio: r.get(1)?,
                        avatar: r.get(2)?,
                        banner: r.get(3)?,
                        edited: r.get::<_, i64>(4)? > 0,
                    })
                },
            )
            .optional()
            .map_err(unavailable)
    }

    fn save_person(&self, user: &UserId, patch: &crate::people::Patch, now: u64) -> Stored<()> {
        self.connection()
            .execute(
                "INSERT INTO people (user, name, bio, avatar, banner, updated_at) \
                 VALUES (?1, COALESCE(?2, ''), COALESCE(?3, ''), NULLIF(?5, ''), NULLIF(?6, ''), ?4) \
                 ON CONFLICT (user) DO UPDATE SET name = COALESCE(?2, name), bio = COALESCE(?3, bio), \
                 avatar = CASE WHEN ?5 IS NULL THEN avatar ELSE NULLIF(?5, '') END, \
                 banner = CASE WHEN ?6 IS NULL THEN banner ELSE NULLIF(?6, '') END, updated_at = ?4",
                params![
                    user.0,
                    patch.name,
                    patch.bio,
                    millis(now),
                    patch.avatar,
                    patch.banner
                ],
            )
            .map(|_| ())
            .map_err(unavailable)
    }
}

#[cfg(all(test, feature = "sqlite"))]
mod tests {
    use super::*;

    #[test]
    fn a_token_works_until_it_expires_or_is_revoked_and_is_not_stored() {
        let db = Database::in_memory().expect("opens");
        let ann = UserId::from("ann");
        let token = db.issue_token(&ann, 100, 50).expect("issued");
        assert_eq!(db.user_of(&token, 149), Ok(Some(ann.clone())));
        assert_eq!(db.user_of(&token, 150), Ok(None), "expired");
        assert_eq!(db.user_of("vivs_guess", 0), Ok(None));
        let stored: Vec<u8> = db
            .connection()
            .query_row("SELECT hash FROM sessions", [], |r| r.get(0))
            .expect("row");
        assert_ne!(stored, token.as_bytes());
        assert_eq!(db.revoke_user(&ann), Ok(1));
        assert_eq!(db.user_of(&token, 101), Ok(None));
    }

    #[test]
    fn expired_tokens_are_cleared_when_a_new_one_is_issued() {
        let db = Database::in_memory().expect("opens");
        let ann = UserId::from("ann");
        db.issue_token(&ann, 0, 10).expect("old");
        db.issue_token(&ann, 100, 50).expect("new");
        let rows: i64 = db
            .connection()
            .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
            .expect("count");
        assert_eq!(rows, 1);
    }

    #[test]
    fn a_name_the_person_changed_is_not_put_back_by_signing_in_again() {
        use crate::people::{Patch, People as _};
        let db = Database::in_memory().expect("opens");
        let ann = UserId::from("ann");
        db.set_name(&ann, "Ann Github").expect("first sign-in");
        let mine = Patch {
            name: Some("Ann".into()),
            bio: Some("Writes Rust.".into()),
            avatar: Some("ann/avatar-1.png".into()),
            banner: Some("ann/banner-2.jpg".into()),
        };
        db.save_person(&ann, &mine, 5).expect("saved");
        db.set_name(&ann, "Ann Github").expect("second sign-in");
        let person = db.person_of(&ann).expect("read").expect("there");
        assert_eq!(person.name.as_deref(), Some("Ann"));
        assert_eq!(person.bio, "Writes Rust.");
        let only_bio = Patch {
            bio: Some(String::new()),
            ..Patch::default()
        };
        db.save_person(&ann, &only_bio, 6).expect("cleared");
        let person = db.person_of(&ann).expect("read").expect("there");
        assert_eq!(
            (person.name.as_deref(), person.bio.as_str()),
            (Some("Ann"), "")
        );
        // A change that names no picture leaves the pictures; an empty one takes just that one away.
        assert_eq!(
            (person.avatar.as_deref(), person.banner.as_deref()),
            (Some("ann/avatar-1.png"), Some("ann/banner-2.jpg"))
        );
        let no_avatar = Patch {
            avatar: Some(String::new()),
            ..Patch::default()
        };
        db.save_person(&ann, &no_avatar, 7).expect("cleared");
        let person = db.person_of(&ann).expect("read").expect("there");
        assert_eq!(
            (person.avatar.as_deref(), person.banner.as_deref()),
            (None, Some("ann/banner-2.jpg"))
        );
        assert_eq!(db.person_of(&"nobody".into()), Ok(None));
    }

    #[test]
    fn a_user_id_with_odd_characters_gets_no_token() {
        let db = Database::in_memory().expect("opens");
        for user in ["", "a b", "a/b", "../x", &"a".repeat(65)] {
            assert!(db.issue_token(&user.into(), 0, 1).is_err(), "{user}");
        }
    }
}
