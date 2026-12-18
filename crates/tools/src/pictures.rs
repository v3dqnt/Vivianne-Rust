//! A tool that sees something (the screen) cannot put a picture in its text result. It leaves the picture here, and the
//! agent loop takes it after the call and shows it to the model beside the results.

use std::sync::Mutex;

/// One picture a tool saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// `image/jpeg` or `image/png`.
    pub media_type: String,
    pub bytes: Vec<u8>,
    /// What it is, in a few words (`The screen, 1280x720.`).
    pub caption: String,
}

/// Tests share the one mailbox, so they take turns.
#[cfg(test)]
pub static TURN: Mutex<()> = Mutex::new(());

static LEFT: Mutex<Vec<Picture>> = Mutex::new(Vec::new());

/// Leaves a picture for the agent loop.
pub fn leave(picture: Picture) {
    LEFT.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(picture);
}

/// Takes every picture left since the last call, oldest first.
#[must_use]
pub fn take() -> Vec<Picture> {
    std::mem::take(
        &mut *LEFT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_come_back_once_in_the_order_they_were_left() {
        let _turn = TURN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = take();
        for caption in ["a", "b"] {
            leave(Picture {
                media_type: "image/jpeg".into(),
                bytes: vec![1],
                caption: caption.into(),
            });
        }
        let got: Vec<String> = take().into_iter().map(|p| p.caption).collect();
        assert_eq!(got, ["a", "b"]);
        assert!(take().is_empty());
    }
}
