//! A message with a credential in it is drawn masked, with a control under it to show it and hide it again. The
//! message itself, its copy and what the model reads are never changed.

use std::collections::HashSet;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, SharedString, div};

use super::ChatView;

/// `draw`s the message at `index`. `open` is what the person has toggled in this thread.
pub fn said(
    index: usize,
    text: &str,
    open: &HashSet<String>,
    draw: impl Fn(&str, &gpui_kit::App) -> AnyElement,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let masked = vivianne_runtime::secrets::mask(text);
    if masked == text {
        return draw(text, cx);
    }
    let key = format!("reveal-{index}");
    let shown = open.contains(&key);
    div()
        .flex()
        .flex_col()
        .child(draw(if shown { text } else { &masked }, cx))
        .child(
            div().flex().justify_end().child(
                Button::new(SharedString::from(key.clone()))
                    .ghost()
                    .xsmall()
                    .label(if shown { "Hide secret" } else { "Show secret" })
                    .on_click(cx.listener(move |chat, _e, _window, cx| chat.toggle_tool(&key, cx))),
            ),
        )
        .into_any_element()
}
