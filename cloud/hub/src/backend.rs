//! What the request handling needs from storage: the project records, and who is signed in. `sqlite` is the one
//! this crate ships; another host brings its own.

use crate::friends::Friends;
use crate::memory::Memories;
use crate::pages::Pages;
use crate::people::People;
use crate::reviews::Reviews;
use crate::threads::Threads;
use crate::usage::Usage;
use vivianne_projects::model::UserId;
use vivianne_projects::store::{Store, StoreError, Stored};

pub trait Backend:
    Store
    + People
    + Pages
    + Reviews
    + Friends
    + Threads
    + Usage
    + Memories
    + crate::jobs::Cells
    + crate::showcase::Showcase
{
    /// A new token for `user`, good until `now + lifetime_ms`. See [`crate::sessions`] for what is kept.
    fn issue_token(&self, user: &UserId, now: u64, lifetime_ms: u64) -> Stored<String>;
    /// Whose token this is, if it is known and not expired.
    fn user_of(&self, token: &str, now: u64) -> Stored<Option<UserId>>;
    fn revoke_token(&self, token: &str) -> Stored<()>;
    /// Keeps the name a person signed in with, if [`crate::sessions::plain_name`] accepts it, and only when they have
    /// none yet: a name they changed themselves is not put back by the next sign-in.
    fn set_name(&self, user: &UserId, name: &str) -> Stored<()>;
    fn name_of(&self, user: &UserId) -> Stored<Option<String>>;
}

/// A storage failure, said on stderr without any record's contents.
pub fn unavailable(e: impl std::fmt::Display) -> StoreError {
    eprintln!("viv-hub: storage: {e}");
    StoreError::Unavailable
}
