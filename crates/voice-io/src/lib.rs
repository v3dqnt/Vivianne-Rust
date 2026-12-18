//! The sockets and devices under `vivianne-voice`: one WebSocket per voice session, and the microphone and speaker.
//! Deciding what to say or hear is `vivianne-voice`'s job; this crate only moves bytes.

pub mod devices;
pub mod mix;
pub mod recorder;
pub mod session;
pub mod socket;
pub mod talk;
#[cfg(test)]
mod testing;
