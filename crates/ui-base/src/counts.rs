//! The added and removed counts of a change, `+3 −1`, the plus in the theme's success colour and the minus in its
//! danger one. The sign and the number stay in the text, so the colour is never the only signal.
//!
//! The text colours are `success` and `danger`, not `diff_added` and `diff_removed`: those two are the dark
//! backgrounds of a diff's lines, and as text on a row they would hardly show.

use gpui_kit::prelude::*;
use gpui_kit::{Div, div, px};

use crate::theme::{self, color};

/// `+3`, with a plus.
#[must_use]
pub fn added_text(added: u64) -> String {
    format!("+{added}")
}

/// `\u{2212}1`, with a true minus sign.
#[must_use]
pub fn removed_text(removed: u64) -> String {
    format!("\u{2212}{removed}")
}

/// `+3 −1` as two coloured words side by side. The caller sets the font and size, which the words inherit.
pub fn added_removed(added: impl Into<u64>, removed: impl Into<u64>) -> Div {
    let p = theme::palette();
    let (plus, minus) = crate::diff_prefs::get().replaced().unwrap_or((p.success, p.danger));
    div()
        .flex_none()
        .flex()
        .gap(px(6.0))
        .child(
            div()
                .text_color(color(plus))
                .child(added_text(added.into())),
        )
        .child(
            div()
                .text_color(color(minus))
                .child(removed_text(removed.into())),
        )
}

#[cfg(test)]
mod tests {
    use super::{added_text, removed_text};

    #[test]
    fn the_sign_and_the_number_are_in_the_text() {
        assert_eq!(added_text(544), "+544");
        // A true minus sign, not a hyphen.
        assert_eq!(removed_text(191), "\u{2212}191");
        assert_eq!(added_text(0), "+0");
    }
}
