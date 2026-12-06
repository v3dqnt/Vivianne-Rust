//! What a person says about themselves: a name, a short bio, and the paths of their pictures. Kept with the name they
//! signed in with. A name or bio the person wrote is never replaced by a later sign-in (see `set_name`), and nothing
//! here is read from a request body except through [`plain_bio`] and `sessions::plain_name`.

use serde::{Deserialize, Serialize};
use vivianne_projects::model::{UserId, has_controls};
use vivianne_projects::store::Stored;

/// The longest bio, in characters.
pub const MAX_BIO: usize = 500;

/// A person's page, as the service holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub name: Option<String>,
    pub bio: String,
    /// Where a picture is kept in the service's file storage. Empty until a picture is set.
    pub avatar: Option<String>,
    pub banner: Option<String>,
    /// Whether the person has ever saved this page themselves, as against a row made by signing in.
    pub edited: bool,
}

/// What to change. A field left out is left alone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Patch {
    pub name: Option<String>,
    pub bio: Option<String>,
}

/// The bio to keep, if it is one: at most [`MAX_BIO`] characters, with new lines allowed and no other control
/// character. Empty is fine (it clears the bio).
#[must_use]
pub fn plain_bio(bio: &str) -> Option<String> {
    let bio = bio.trim();
    let plain = bio.chars().count() <= MAX_BIO && !has_controls(&bio.replace(['\n', '\r'], " "));
    plain.then(|| bio.replace("\r\n", "\n").replace('\r', "\n"))
}

pub trait People {
    /// The page of `user`, if they have one.
    fn person_of(&self, user: &UserId) -> Stored<Option<Person>>;
    /// Applies `patch` to the page of `user`, making it if there is none. `now` is milliseconds since 1970.
    fn save_person(&self, user: &UserId, patch: &Patch, now: u64) -> Stored<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bio_is_short_plain_text_with_line_breaks() {
        assert_eq!(plain_bio("  hi\r\nthere "), Some("hi\nthere".into()));
        assert_eq!(plain_bio(""), Some(String::new()));
        assert!(plain_bio("bell\u{7}").is_none());
        assert!(plain_bio(&"a".repeat(MAX_BIO + 1)).is_none());
        assert!(
            plain_bio(&"é".repeat(MAX_BIO)).is_some(),
            "counted in characters"
        );
    }
}
