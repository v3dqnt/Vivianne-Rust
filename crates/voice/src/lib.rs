//! Speaking to Vivianne: audio in the shape the services want, and the two conversations the app has with them
//! (dictation into the composer, and live voice). Everything here is pure: no microphone, speaker, socket or clock.
//! The plan is in `docs/plans/voice.md`.

pub mod bargein;
pub mod dictation;
pub mod live;
pub mod pcm;
pub mod tools;
