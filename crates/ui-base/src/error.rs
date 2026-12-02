//! A failure in words: "Error: ..." in the danger colour, never dim text and never colour alone.

use gpui_kit::prelude::*;
use gpui_kit::{SharedString, div};

use crate::theme::{self, color};

/// What went wrong, as a line of small text.
pub fn error_text(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_color(color(theme::palette().danger))
        .text_sm()
        .child(SharedString::from(format!("Error: {}", text.into())))
}
