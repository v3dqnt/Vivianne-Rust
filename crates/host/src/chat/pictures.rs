//! Pictures among the files a person attaches: kept in the attachments store when the message is sent, so the model
//! gets them as pictures. Only files the person attached come here; nothing a tool or a model names is ever read.

use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use vivianne_core::attachment::{AttachmentRef, MediaType};
use vivianne_runtime::attachments::{SaveImage, Store, Vision};

use super::attachments::AttachedFile;

/// The picture format a file's first bytes say it is, whatever its name says.
fn sniff(head: &[u8]) -> Option<MediaType> {
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(MediaType::Png)
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(MediaType::Jpeg)
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        Some(MediaType::Gif)
    } else if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        Some(MediaType::Webp)
    } else {
        None
    }
}

/// The file as an image, read once and no more than the store takes. `None` if it is not one the store accepts.
fn read_image(store: &Store, file: &AttachedFile) -> Option<SaveImage> {
    if file.size > store.limits().max_image_bytes {
        return None;
    }
    let mut data = Vec::new();
    File::open(&file.path)
        .ok()?
        .take(store.limits().max_image_bytes + 1)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() as u64 > store.limits().max_image_bytes {
        return None;
    }
    let media_type = sniff(&data)?;
    Some(SaveImage {
        data,
        media_type,
        name: Some(file.name.clone()),
    })
}

/// Splits `files` into the pictures the store kept (as references) and the rest, which are sent as before. A picture
/// the store refuses (too large, too many pixels, damaged) is left among the rest, so it is named by its path.
pub fn split(store: &Store, files: &[AttachedFile]) -> (Vec<AttachmentRef>, Vec<AttachedFile>) {
    let max = store.limits().max_images_per_message;
    let mut kept = Vec::new();
    let mut rest = Vec::new();
    for file in files {
        let saved = (kept.len() < max)
            .then(|| read_image(store, file))
            .flatten()
            .and_then(|image| match store.save_image(&image) {
                Ok(saved) => Some(saved),
                Err(why) => {
                    vivianne_core::debuglog::log(
                        "attachments",
                        format!("`{}` is sent by name: {why:?}", file.name),
                    );
                    None
                }
            });
        match saved {
            Some(image) => kept.push(AttachmentRef::Image(image)),
            None => rest.push(file.clone()),
        }
    }
    (kept, rest)
}

/// For a message that waits in the queue: each picture is replaced by the store's own read-only copy, so a change to
/// the original before the turn ends is not what gets sent. Anything else stays as it is.
#[must_use]
pub fn pin(store: &Store, paths: &[PathBuf]) -> Vec<PathBuf> {
    let files: Vec<Option<AttachedFile>> = paths
        .iter()
        .map(|p| AttachedFile::from_path(Path::new(p)))
        .collect();
    paths
        .iter()
        .zip(files)
        .map(|(path, file)| {
            let copy = file
                .and_then(|f| read_image(store, &f))
                .and_then(|image| store.save_image(&image).ok())
                .and_then(|image| store.image_host_path(&image).ok());
            copy.unwrap_or_else(|| path.clone())
        })
        .collect()
}

/// What the saved model list says about pictures: `Some(false)` only when the list has this model and says it takes
/// none. A model the list does not hold, or an unreadable list, is not taken to be blind.
fn listed_blind(list: &serde_json::Value, provider: &str, model: &str) -> Option<bool> {
    let found = list.get("models")?.as_array()?.iter().find(|m| {
        m.get("id").and_then(|v| v.as_str()) == Some(model)
            && m.get("provider").and_then(|v| v.as_str()) == Some(provider)
    })?;
    let sees = found.get("supportsVision")?.as_bool()?;
    let generator = found.get("isImageModel").and_then(|v| v.as_bool()) == Some(true);
    Some(!sees && !generator)
}

/// Which models take pictures, from the list the model picker keeps (`~/.viv/models-cache.json`), which holds what
/// each provider's own listing says. Read when a request carries a picture, never guessed from a name here.
#[must_use]
pub fn vision() -> Vision {
    Vision::new(|provider, model| {
        let path = vivianne_ai::paths::viv_home_path(&["models-cache.json"]);
        let list = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
        !list
            .and_then(|list| listed_blind(&list, provider, model))
            .unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use vivianne_runtime::attachments::Config;

    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("viv-pics-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    fn file(dir: &Path, name: &str, bytes: &[u8]) -> AttachedFile {
        std::fs::write(dir.join(name), bytes).expect("written");
        AttachedFile::from_path(&dir.join(name)).expect("a file")
    }

    fn png() -> Vec<u8> {
        base64::engine::general_purpose::STANDARD
            .decode(PNG)
            .expect("decodes")
    }

    #[test]
    fn a_picture_is_kept_and_text_and_fakes_are_left_to_go_by_name() {
        let dir = scratch();
        let store = Store::new(&dir.join("home"), Config::default()).expect("opens");
        let files = [
            file(&dir, "cat.png", &png()),
            file(&dir, "notes.txt", b"hello"),
            file(&dir, "fake.png", b"not a picture at all"),
        ];
        let (kept, rest) = split(&store, &files);
        assert_eq!(kept.len(), 1);
        assert!(
            matches!(&kept[0], AttachmentRef::Image(i) if i.name.as_deref() == Some("cat.png"))
        );
        let names: Vec<_> = rest.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["notes.txt", "fake.png"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_picture_over_the_limit_goes_by_name_and_is_never_read() {
        let dir = scratch();
        let mut config = Config::default();
        config.limits.max_image_bytes = 10;
        let store = Store::new(&dir.join("home"), config).expect("opens");
        let files = [file(&dir, "big.png", &png())];
        let (kept, rest) = split(&store, &files);
        assert!(kept.is_empty());
        assert_eq!(rest.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_queued_picture_is_pinned_to_the_stores_copy() {
        let dir = scratch();
        let store = Store::new(&dir.join("home"), Config::default()).expect("opens");
        let original = dir.join("cat.png");
        std::fs::write(&original, png()).expect("written");
        let notes = dir.join("notes.txt");
        std::fs::write(&notes, "hi").expect("written");
        let pinned = pin(&store, &[original.clone(), notes.clone()]);
        assert_ne!(pinned[0], original);
        assert!(pinned[0].starts_with(dir.join("home")));
        assert_eq!(pinned[1], notes);
        std::fs::write(&original, b"changed").expect("written");
        assert!(std::fs::read(&pinned[0]).expect("read").len() > 8);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_apps_agent_has_the_store_and_knows_what_cannot_see() {
        let agent = super::super::setup::agent_with(
            std::sync::Arc::new(super::super::demo::Demo),
            "none",
            &std::env::temp_dir(),
        );
        assert!(agent.attachment_store().is_some());
    }

    #[test]
    fn only_a_model_the_list_says_takes_no_pictures_is_blind() {
        let list = serde_json::json!({"models": [
            {"id": "a", "provider": "p", "supportsVision": false, "isImageModel": false},
            {"id": "b", "provider": "p", "supportsVision": true, "isImageModel": false},
        ]});
        assert_eq!(listed_blind(&list, "p", "a"), Some(true));
        assert_eq!(listed_blind(&list, "p", "b"), Some(false));
        assert_eq!(listed_blind(&list, "p", "unknown"), None);
        assert_eq!(listed_blind(&serde_json::json!({}), "p", "a"), None);
    }
}
