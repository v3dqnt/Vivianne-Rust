//! Keyboard reach for a clickable row. A `div().id(..).on_click(..)` is not a tab stop by itself; `.reachable(&handle)`
//! makes it one. GPUI turns Enter and Space on a focused element into its click, so the row's own `on_click` is the
//! one action, and a ring drawn inside the row (so no layout shift and no clipping by a scroll area) shows where
//! the focus is while the person uses the keyboard.
//!
//! GPUI keeps the row's focus handle itself, by the row's id, so the owning view stores nothing. A view that must
//! move focus itself (a tab row) keeps its own handles and gives them with [`Reachable::reachable_with`].

use gpui_kit::prelude::*;
use gpui_kit::{
    BoxShadow, Div, FocusHandle, Stateful, StyleRefinement, px,
};

use crate::theme::{self, palette};

/// The way an arrow key moves between rows or tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Prev,
    Next,
}

/// Up and Down for a list, Left and Right for a row of tabs.
#[must_use]
pub fn arrow(key: &str, horizontal: bool) -> Option<Step> {
    match (key, horizontal) {
        ("up", false) | ("left", true) => Some(Step::Prev),
        ("down", false) | ("right", true) => Some(Step::Next),
        _ => None,
    }
}

/// The neighbour of `index` among `len` items, past the end coming round to the other.
#[must_use]
pub fn wrap(index: usize, len: usize, step: Step) -> usize {
    if len == 0 {
        return 0;
    }
    match step {
        Step::Next => (index + 1) % len,
        Step::Prev => (index + len - 1) % len,
    }
}

/// What a row looks like while the keyboard is on it: a 2px accent line inside its edge, and one surface step lighter.
/// The line is the accent text colour, which holds 3:1 against the surfaces the theme derives.
#[must_use]
pub fn ring(style: StyleRefinement) -> StyleRefinement {
    let mut style = style.bg(theme::color(palette().surface_2));
    style.box_shadow = Some(vec![
        BoxShadow::new(px(0.0), px(0.0), gpui_kit::Hsla::from(theme::color(palette().accent_text)))
            .spread_radius(px(2.0))
            .inset(),
    ]);
    style
}

/// The ring for an element whose picture would cover an inset line: a 2px accent border, which takes its width out
/// of the element's own box, so the picture is laid out inside it.
#[must_use]
pub fn ring_border(style: StyleRefinement) -> StyleRefinement {
    style
        .border_2()
        .border_color(theme::color(palette().accent_text))
}

/// Makes a clickable row a tab stop with a focus ring.
pub trait Reachable: Sized {
    /// As [`Reachable::reachable`], with the ring as a border, for an element whose picture fills it.
    #[must_use]
    fn reachable_framed(self) -> Self;
    /// Tab reaches the row, Enter and Space click it.
    #[must_use]
    fn reachable(self) -> Self;
    /// As [`Reachable::reachable`], and Up and Down move to the row before or after it in the tab order.
    #[must_use]
    fn reachable_list(self) -> Self;
    /// As [`Reachable::reachable`], with a focus handle the caller keeps (to focus the row itself).
    #[must_use]
    fn reachable_with(self, handle: &FocusHandle) -> Self;
}

impl Reachable for Stateful<Div> {
    fn reachable(self) -> Self {
        self.tab_index(0).focus_visible(ring)
    }

    fn reachable_framed(self) -> Self {
        self.tab_index(0).focus_visible(ring_border)
    }

    fn reachable_with(self, handle: &FocusHandle) -> Self {
        self.track_focus(handle).tab_index(0).focus_visible(ring)
    }

    fn reachable_list(self) -> Self {
        self.reachable()
            .on_key_down(|event, window, cx| match arrow(&event.keystroke.key, false) {
                Some(Step::Prev) => window.focus_prev(cx),
                Some(Step::Next) => window.focus_next(cx),
                None => {}
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_belong_to_their_axis() {
        assert_eq!(arrow("down", false), Some(Step::Next));
        assert_eq!(arrow("up", false), Some(Step::Prev));
        assert_eq!(arrow("right", true), Some(Step::Next));
        assert_eq!(arrow("left", true), Some(Step::Prev));
        // A list does not take Left and Right, nor a tab row Up and Down.
        assert_eq!(arrow("left", false), None);
        assert_eq!(arrow("down", true), None);
        assert_eq!(arrow("enter", false), None);
    }

    #[test]
    fn stepping_wraps_round() {
        assert_eq!(wrap(0, 3, Step::Prev), 2);
        assert_eq!(wrap(2, 3, Step::Next), 0);
        assert_eq!(wrap(1, 3, Step::Next), 2);
        assert_eq!(wrap(1, 3, Step::Prev), 0);
        assert_eq!(wrap(0, 1, Step::Next), 0);
        assert_eq!(wrap(0, 0, Step::Next), 0);
    }
}
