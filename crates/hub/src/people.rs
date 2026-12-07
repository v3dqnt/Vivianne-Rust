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
    /// A picture's path in file storage (see [`plain_picture`]); an empty one takes the picture away.
    pub avatar: Option<String>,
    pub banner: Option<String>,
}

/// Which picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    Avatar,
    Banner,
}

/// The path to keep for `user`'s picture, if it is one: `<user>/avatar-<number>.<ext>` (or `banner-`) with a known
/// extension, exactly what the file bucket lets that person write. An empty path is fine (it takes the picture away).
/// Anything else, a path into someone else's folder included, is refused.
#[must_use]
pub fn plain_picture(user: &UserId, which: Picture, path: &str) -> Option<String> {
    if path.is_empty() {
        return Some(String::new());
    }
    let label = match which {
        Picture::Avatar => "avatar-",
        Picture::Banner => "banner-",
    };
    let rest = path.strip_prefix(user.0.as_str())?.strip_prefix('/')?;
    let (stamp, ext) = rest.strip_prefix(label)?.split_once('.')?;
    let stamp_ok = (1..=16).contains(&stamp.len()) && stamp.bytes().all(|b| b.is_ascii_digit());
    let ext_ok = matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "gif");
    (stamp_ok && ext_ok).then(|| path.to_owned())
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

    #[test]
    fn a_picture_path_is_one_in_the_persons_own_folder() {
        let ann = UserId::from("user_ann");
        let kept = |which, path: &str| plain_picture(&ann, which, path);
        assert_eq!(
            kept(Picture::Avatar, "user_ann/avatar-1700000000000.png"),
            Some("user_ann/avatar-1700000000000.png".into())
        );
        assert_eq!(kept(Picture::Banner, ""), Some(String::new()));
        for bad in [
            "user_bob/avatar-1.png",
            "user_ann/banner-1.png",
            "user_ann/avatar-1.svg",
            "user_ann/avatar-x.png",
            "user_ann/avatar-.png",
            "user_ann/../user_bob/avatar-1.png",
            "user_ann/avatar-1.png/x",
            "user_ann2/avatar-1.png",
            "/user_ann/avatar-1.png",
            "https://example.com/a.png",
        ] {
            assert_eq!(kept(Picture::Avatar, bad), None, "{bad}");
        }
    }
}
