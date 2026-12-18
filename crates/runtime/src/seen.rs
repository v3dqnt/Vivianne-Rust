//! What a tool saw (a picture of the screen) shown to the model: the pictures a tool left are kept in the attachments
//! store like any attached image, and one message from the app carries them to the next model call.

use vivianne_attachments::{SaveImage, Store};
use vivianne_core::Message;
use vivianne_core::attachment::{AttachmentRef, MediaType};
use vivianne_core::context::ContextSource;
use vivianne_tools::pictures::Picture;

/// One message with every picture that could be kept, or `None` if there is nothing to show.
#[must_use]
pub fn message(store: &Store, pictures: Vec<Picture>) -> Option<Message> {
    let mut attachments = Vec::new();
    let mut captions = Vec::new();
    for picture in pictures {
        let media_type = if picture.media_type == "image/png" {
            MediaType::Png
        } else {
            MediaType::Jpeg
        };
        let saved = store.save_image(&SaveImage {
            data: picture.bytes,
            media_type,
            name: Some("screen".to_owned()),
        });
        match saved {
            Ok(image) => {
                attachments.push(AttachmentRef::Image(image));
                captions.push(picture.caption);
            }
            Err(e) => {
                vivianne_core::debuglog::log("seen", format!("a picture was not kept: {e:?}"))
            }
        }
    }
    if attachments.is_empty() {
        return None;
    }
    let mut message = Message::context(captions.join(" "), ContextSource::Reminder);
    message.attachments = attachments;
    Some(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

    fn store() -> (Store, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("viv-seen-{}", uuid::Uuid::new_v4()));
        (
            Store::new(&dir, vivianne_attachments::Config::default()).expect("opens"),
            dir,
        )
    }

    #[test]
    fn a_picture_becomes_one_message_with_the_image_attached() {
        let (store, dir) = store();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(PNG)
            .expect("decodes");
        let pic = Picture {
            media_type: "image/png".into(),
            bytes,
            caption: "The screen, 1x1.".into(),
        };
        let message = message(&store, vec![pic]).expect("a message");
        assert_eq!(message.attachments.len(), 1);
        assert!(message.text.contains("The screen, 1x1."));
        assert!(
            message.context.is_some(),
            "it is the app's word, not the person's"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn nothing_seen_is_no_message_and_a_bad_picture_is_dropped() {
        let (store, dir) = store();
        assert!(message(&store, vec![]).is_none());
        let bad = Picture {
            media_type: "image/jpeg".into(),
            bytes: vec![1, 2, 3],
            caption: "x".into(),
        };
        assert!(message(&store, vec![bad]).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
