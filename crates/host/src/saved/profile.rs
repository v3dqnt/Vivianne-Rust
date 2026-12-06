//! The person's profile: a name, a photo and a banner, kept in `~/.viv/profile/`. It is only ever shown in this app
//! (the Account page); nothing here is sent anywhere. A first sign-in may fill a blank name and photo from the account
//! (`adopt`), and what the person set themselves is never replaced. A picked image is copied into the folder under a new name each
//! time, so a changed picture is never confused with the one drawn before, and the old copy is removed.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// The largest picture taken.
pub const MAX_IMAGE_BYTES: u64 = 12 * 1024 * 1024;
const EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    name: String,
    /// File names inside the profile folder.
    #[serde(default)]
    avatar: Option<String>,
    #[serde(default)]
    banner: Option<String>,
}

/// What the Account page shows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Profile {
    pub name: String,
    pub avatar: Option<PathBuf>,
    pub banner: Option<PathBuf>,
}

/// Which picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Avatar,
    Banner,
}

fn dir() -> PathBuf {
    vivianne_ai::paths::viv_home_path(&["profile"])
}

fn file(dir: &Path) -> PathBuf {
    dir.join("profile.json")
}

static CACHE: Mutex<Option<Profile>> = Mutex::new(None);

/// A name for someone who has not chosen one: the account's own, else "You".
fn default_name() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .ok()
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "You".to_owned())
}

fn saved_in(dir: &Path) -> Saved {
    std::fs::read_to_string(file(dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn read_in(dir: &Path) -> Profile {
    let saved = saved_in(dir);
    let existing = |name: Option<String>| name.map(|n| dir.join(n)).filter(|p| p.is_file());
    Profile {
        name: if saved.name.trim().is_empty() {
            default_name()
        } else {
            saved.name
        },
        avatar: existing(saved.avatar),
        banner: existing(saved.banner),
    }
}

/// The profile, read from disk the first time and kept after.
#[must_use]
pub fn current() -> Profile {
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    cache.get_or_insert_with(|| read_in(&dir())).clone()
}

fn write_in(dir: &Path, profile: &Profile) -> Result<(), String> {
    let name_of = |p: &Option<PathBuf>| {
        p.as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
    };
    let saved = Saved {
        name: profile.name.clone(),
        avatar: name_of(&profile.avatar),
        banner: name_of(&profile.banner),
    };
    vivianne_ai::paths::write_json_atomic(&file(dir), &saved)
}

fn update(change: impl FnOnce(&mut Profile) -> Option<PathBuf>) -> Result<(), String> {
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    update_in(&mut cache, &dir(), change)
}

/// Applies `change` to the profile in `slot` (read from `dir` when nothing is cached yet), saves it, and removes the
/// picture file `change` says it replaced. The cache only takes the change once the disk has it.
fn update_in(
    slot: &mut Option<Profile>,
    dir: &Path,
    change: impl FnOnce(&mut Profile) -> Option<PathBuf>,
) -> Result<(), String> {
    let mut profile = slot.clone().unwrap_or_else(|| read_in(dir));
    let superseded = change(&mut profile);
    write_in(dir, &profile)?;
    *slot = Some(profile);
    if let Some(old) = superseded {
        // The old copy is ours to remove; if it is already gone, nothing is lost.
        let _ = std::fs::remove_file(old);
    }
    Ok(())
}

/// Sets the display name. An empty name goes back to the default.
pub fn set_name(name: &str) -> Result<(), String> {
    let name: String = name.trim().chars().take(60).collect();
    update(|p| {
        p.name = if name.is_empty() {
            default_name()
        } else {
            name
        };
        None
    })
}

/// Why a file cannot be a profile picture, if it cannot.
pub fn check_image(source: &Path) -> Result<String, String> {
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err(format!("A picture is a {} file.", EXTENSIONS.join(", ")));
    }
    let size = std::fs::metadata(source).map_err(|e| e.to_string())?.len();
    if size > MAX_IMAGE_BYTES {
        return Err(format!(
            "That picture is over {} MB.",
            MAX_IMAGE_BYTES / 1024 / 1024
        ));
    }
    Ok(ext)
}

/// Copies `source` in as the avatar or banner and removes the one it replaces.
pub fn set_image(kind: Kind, source: &Path) -> Result<(), String> {
    let ext = check_image(source)?;
    let folder = dir();
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let label = if kind == Kind::Avatar {
        "avatar"
    } else {
        "banner"
    };
    let name = format!("{label}-{stamp}.{ext}");
    std::fs::copy(source, folder.join(&name)).map_err(|e| e.to_string())?;
    let saved = update(|p| {
        let slot = if kind == Kind::Avatar {
            &mut p.avatar
        } else {
            &mut p.banner
        };
        slot.replace(folder.join(&name))
    });
    if saved.is_err() {
        // Nothing refers to the copy, so it is removed rather than left behind.
        let _ = std::fs::remove_file(folder.join(&name));
    }
    saved
}

/// Goes back to no picture, for both the photo and the banner. The first failure is the one reported.
pub fn clear_pictures() -> Result<(), String> {
    let avatar = clear_image(Kind::Avatar);
    let banner = clear_image(Kind::Banner);
    avatar.and(banner)
}

/// Goes back to no picture.
pub fn clear_image(kind: Kind) -> Result<(), String> {
    update(|p| {
        let slot = if kind == Kind::Avatar {
            &mut p.avatar
        } else {
            &mut p.banner
        };
        slot.take()
    })
}

/// What a sign-in fills in: the name and photo the account has, for whoever has not set their own. Never replaces a
/// name or a photo the person chose. Best-effort: the caller may drop an error.
pub fn adopt(name: Option<&str>, picture: Option<(&[u8], &str)>) -> Result<(), String> {
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    adopt_in(&mut cache, &dir(), name, picture)
}

/// Whether there is no photo yet, so a caller can skip fetching one.
#[must_use]
pub fn lacks_photo() -> bool {
    current().avatar.is_none()
}

fn adopt_in(
    slot: &mut Option<Profile>,
    dir: &Path,
    name: Option<&str>,
    picture: Option<(&[u8], &str)>,
) -> Result<(), String> {
    let saved = saved_in(dir);
    // A name is "not chosen" while it is blank or still the one made up from the computer's account.
    let unchosen = saved.name.trim().is_empty() || saved.name == default_name();
    let name = name
        .map(|n| n.trim().chars().take(60).collect::<String>())
        .filter(|n| !n.is_empty() && !n.chars().any(char::is_control))
        .filter(|_| unchosen);
    let picture = picture
        .filter(|(bytes, ext)| EXTENSIONS.contains(ext) && bytes.len() as u64 <= MAX_IMAGE_BYTES)
        .filter(|_| read_in(dir).avatar.is_none());
    if name.is_none() && picture.is_none() {
        return Ok(());
    }
    let file = match picture {
        Some((bytes, ext)) => {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            let path = dir.join(format!("avatar-{stamp}.{ext}"));
            std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
            Some(path)
        }
        None => None,
    };
    let saved = update_in(slot, dir, |p| {
        if let Some(name) = name {
            p.name = name;
        }
        if let Some(path) = &file {
            p.avatar = Some(path.clone());
        }
        None
    });
    if saved.is_err()
        && let Some(path) = file
    {
        // Nothing refers to the copy, so it is removed rather than left behind.
        let _ = std::fs::remove_file(path);
    }
    saved
}

/// Up to two capital letters for a name with no photo (whole characters, so an emoji or an accent is not cut).
#[must_use]
pub fn initials(name: &str) -> String {
    crate::text::initials(name)
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod saving_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("viv-profile-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("creates");
        dir
    }

    #[test]
    fn initials_are_the_first_letters_of_up_to_two_words() {
        assert_eq!(initials("ada lovelace byron"), "AL");
        assert_eq!(initials("vedant"), "V");
        assert_eq!(initials("   "), "?");
    }

    #[test]
    fn only_small_pictures_of_known_kinds_are_taken() {
        let dir = temp();
        let png = dir.join("a.PNG");
        std::fs::write(&png, b"x").expect("writes");
        assert_eq!(check_image(&png).expect("ok"), "png");
        let exe = dir.join("a.exe");
        std::fs::write(&exe, b"x").expect("writes");
        assert!(check_image(&exe).is_err());
        let big = dir.join("big.jpg");
        let file = std::fs::File::create(&big).expect("creates");
        file.set_len(MAX_IMAGE_BYTES + 1).expect("sizes");
        assert!(check_image(&big).unwrap_err().contains("MB"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_saved_profile_reads_back_and_a_missing_picture_is_dropped() {
        let dir = temp();
        let avatar = dir.join("avatar-1.png");
        std::fs::write(&avatar, b"x").expect("writes");
        write_in(
            &dir,
            &Profile {
                name: "Ada".into(),
                avatar: Some(avatar.clone()),
                banner: Some(dir.join("banner-gone.png")),
            },
        )
        .expect("saves");
        let back = read_in(&dir);
        assert_eq!((back.name.as_str(), back.avatar), ("Ada", Some(avatar)));
        assert!(back.banner.is_none(), "a picture that is gone is not shown");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
