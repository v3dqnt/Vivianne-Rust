//! Opening and closing: a part grows from nothing to its height and fades in, or the reverse, in under a fifth of a
//! second. With the system's animations off it simply appears and goes.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Animation, AnimationExt as _, AnyElement, SharedString, div, ease_out_quint, px};

/// How long opening and closing take.
pub const MOVE: Duration = Duration::from_millis(220);
/// How often a moving row is measured again, and for how many times: a little past the end of the movement.
pub const FRAME: Duration = Duration::from_millis(16);
pub const FRAMES: u32 = 16;

/// Whether a tool call is open, given whether the person has flipped it and whether it failed (failures start open).
#[must_use]
pub fn open_after(flipped: bool, failed: bool) -> bool {
    flipped != failed
}

fn moving(id: String, part: impl IntoElement, height: f32, opening: bool) -> AnyElement {
    if vivianne_ui_base::motion::reduced() {
        return if opening { part.into_any_element() } else { div().into_any_element() };
    }
    div()
        .overflow_hidden()
        .child(part)
        .with_animation(SharedString::from(id), Animation::new(MOVE).with_easing(ease_out_quint()), move |held, at| {
            let shown = if opening { at } else { 1.0 - at };
            // Once fully open the height limit is lifted, so a part taller than expected is never cut.
            let held = held.opacity(shown);
            if opening && at >= 1.0 { held } else { held.max_h(px(height * shown)) }
        })
        .into_any_element()
}

/// `part` opening, to about `height` pixels.
#[must_use]
pub fn reveal(id: String, part: impl IntoElement, height: f32) -> AnyElement {
    moving(format!("{id}-open"), part, height, true)
}

/// `part` closing from about `height` pixels.
#[must_use]
pub fn conceal(id: String, part: impl IntoElement, height: f32) -> AnyElement {
    moving(format!("{id}-close"), part, height, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_call_starts_open_and_any_call_can_be_flipped() {
        assert!(!open_after(false, false));
        assert!(open_after(false, true));
        assert!(open_after(true, false));
        assert!(!open_after(true, true), "a failed one can be closed");
    }

    #[test]
    fn a_moving_row_is_measured_until_the_movement_has_ended() {
        assert!(FRAME * FRAMES >= MOVE);
    }
}
