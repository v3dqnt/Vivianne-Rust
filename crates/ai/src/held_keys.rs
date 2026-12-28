//! Keys held in this process's memory and nowhere else, for a machine the service rented (`viv work --cloud
//! --setup`): commands there can read every file, so none may hold a key. Once switched on it stays on, and the
//! keychain and `auth.json` are no longer read.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

static HELD: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

/// From here on, this process's keys are the ones [`hold`] was given.
pub fn switch_on() {
    HELD.get_or_init(Mutex::default);
}

#[must_use]
pub fn is_on() -> bool {
    HELD.get().is_some()
}

/// Keeps `provider`'s key, or drops it. Does nothing until switched on.
pub fn hold(provider: &str, key: Option<&str>) {
    let Some(held) = HELD.get() else { return };
    let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
    match key {
        Some(key) => held.insert(provider.to_owned(), key.to_owned()),
        None => held.remove(provider),
    };
}

pub(crate) fn key(provider: &str) -> Option<String> {
    let held = HELD.get()?.lock().unwrap_or_else(PoisonError::into_inner);
    held.get(provider).cloned()
}
