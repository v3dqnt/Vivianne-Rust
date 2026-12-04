//! Whether the person asked the system for less motion. Every animation in the app asks here, so one setting governs
//! them all: with it on, a spinner becomes a still icon with a word and nothing slides or fades.

use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, IconName, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Hsla, SharedString, div, px};

/// How long an answer from the system is trusted, so asking every frame costs a lock and a clock read.
const REREAD: Duration = Duration::from_secs(1);

/// The last answer and when it was read.
struct Cache {
    read_at: Option<Instant>,
    value: bool,
}

impl Cache {
    /// The cached value, or a fresh one from `read` when there is none or it is older than [`REREAD`].
    fn get(&mut self, now: Instant, read: impl FnOnce() -> bool) -> bool {
        let fresh = self
            .read_at
            .is_some_and(|at| now.saturating_duration_since(at) < REREAD);
        if !fresh {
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

/// True when the system's "show animations" setting is off. Re-read at most once a second.
#[must_use]
pub fn reduced() -> bool {
    CACHE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(Instant::now(), read_system)
}

/// Tells the toolkit what the system asks for, so its own animations (the gliding caret among them) hold still too.
pub fn follow_system(cx: &mut App) {
    cx.set_reduce_motion(reduced());
}

/// Windows' "Show animations in Windows" (`SPI_GETCLIENTAREAANIMATION`), through the WinRT `UISettings`, which reports
/// the same switch with a safe API (the workspace denies `unsafe`). Unreadable counts as animations on.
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

/// A busy mark: the turning spinner, or the same icon standing still when motion is reduced.
#[must_use]
pub fn spinner(size: Size, color: Option<Hsla>) -> AnyElement {
    if reduced() {
        Icon::new(IconName::Loader)
            .with_size(size)
            .when_some(color, |icon, color| icon.text_color(color))
            .into_any_element()
    } else {
        Spinner::new()
            .with_size(size)
            .when_some(color, |spinner, color| spinner.color(color))
            .into_any_element()
    }
}

/// A busy mark with the word for what is being waited for, so a busy screen is not only a turning shape.
#[must_use]
pub fn busy(label: impl Into<SharedString>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(spinner(Size::Small, None))
        .child(label.into())
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_read_once_a_second_not_every_call() {
        let start = Instant::now();
        let mut cache = Cache {
            read_at: None,
            value: false,
        };
        let mut reads = 0;
        assert!(cache.get(start, || {
            reads += 1;
            true
        }));
        // Within the second the old answer stands, even if the system now says otherwise.
        assert!(cache.get(start + Duration::from_millis(900), || {
            reads += 1;
            false
        }));
        assert_eq!(reads, 1);
        assert!(!cache.get(start + Duration::from_millis(1000), || {
            reads += 1;
            false
        }));
        assert_eq!(reads, 2);
    }
}
