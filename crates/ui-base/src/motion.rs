//! Whether the person asked the system for less motion. Every animation in the app asks here, so one setting governs
//! them all: with it on, a spinner becomes a still icon with a word and nothing slides or fades.

/// True when the system's "show animations" setting is off. Until the real read is written this is always false.
#[must_use]
pub fn reduced() -> bool {
    false
}
