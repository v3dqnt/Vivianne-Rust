//! A line of text that is cut with an ellipsis where it does not fit and says the whole of it when hovered. For
//! values of no fixed length: a path, a command, a title, a name (B5, B6, B7).

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{Div, SharedString, Stateful, div};

/// `text` on one line, shrinkable (`min_w(0)`), with the full text in a tooltip. `id` must be unique on its screen.
pub fn clipped(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text: SharedString = text.into();
    let whole = text.clone();
    div()
        .id(id.into())
        .min_w_0()
        .truncate()
        .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
        .child(text)
}
