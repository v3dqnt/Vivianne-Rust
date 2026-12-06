//! Whether the person has asked the system to hold still.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The setting is asked for again at most this often.
const REREAD: Duration = Duration::from_secs(1);

struct Cache {
    read_at: Option<Instant>,
    value: bool,
}

impl Cache {
    fn get(&mut self, now: Instant, read: impl FnOnce() -> bool) -> bool {
        if !self
            .read_at
            .is_some_and(|at| now.saturating_duration_since(at) < REREAD)
        {
            self.value = read();
            self.read_at = Some(now);
        }
        self.value
    }
}

static CACHE: Mutex<Cache> = Mutex::new(Cache {
    read_at: None,
    value: false,
});

/// True when the system's "show animations" setting is off.
#[must_use]
pub fn reduced() -> bool {
    CACHE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(Instant::now(), read_system)
}

/// Windows' "Show animations in Windows", through the `WinRT` `UISettings`, which reports the switch with a safe API.
/// Unreadable counts as animations on.
#[cfg(windows)]
fn read_system() -> bool {
    windows::UI::ViewManagement::UISettings::new()
        .and_then(|settings| settings.AnimationsEnabled())
        .is_ok_and(|enabled| !enabled)
}

#[cfg(not(windows))]
fn read_system() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_is_asked_once_a_second_at_most() {
        let mut cache = Cache {
            read_at: None,
            value: false,
        };
        let start = Instant::now();
        assert!(cache.get(start, || true));
        assert!(
            cache.get(start + Duration::from_millis(900), || false),
            "too soon to ask again"
        );
        assert!(!cache.get(start + Duration::from_secs(2), || false));
    }
}
