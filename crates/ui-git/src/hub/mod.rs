//! The GitHub tabs: pull requests with their checks and reviews, Actions runs with their jobs and logs, issues,
//! and releases. Each is a list on the left and the picked item on the right, read from GitHub as the user opens
//! it; the buttons act as the user, so they are not gated.

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::base::input::TextareaState;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::Size;
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, SharedString, Subscription, Window, div,
    px,
};
use serde_json::{Value, json};
use vivianne_tools::git::time;

use super::ui::{
    self, Act, Load, at, detail_head, list, list_row, muted, n, pill, problem, s, split,
    status_mark,
};
use crate::theme::{self, color};

mod actions;
mod guide;
mod issues;
mod linear;
mod logs;
mod merge;
mod pr_detail;
mod prs;
mod releases;
mod review;

pub use self::actions::Actions;
pub use self::issues::Issues;
pub use self::prs::Prs;
pub use self::releases::Releases;

/// What a GitHub tab asks the page to do.
#[derive(Debug, Clone)]
pub enum HubEvent {
    /// Check out a pull request's branch.
    Checkout { branch: String, pr: u64 },
    /// Something changed on GitHub: the header's counts are stale.
    Changed,
}

fn markdown(id: impl Into<SharedString>, text: &str) -> AnyElement {
    div()
        .text_size(theme::rem(13.0))
        .child(TextView::markdown(id.into(), text.to_owned()).selectable(true))
        .into_any_element()
}

fn loading() -> AnyElement {
    loading_with("Loading…")
}

/// The spinner with what is being waited for, so a busy screen is not only a turning shape.
pub(crate) fn loading_with(what: &str) -> AnyElement {
    div()
        .p(px(16.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(vivianne_ui_base::motion::spinner(Size::Small, None))
        .child(
            div()
                .text_color(crate::theme::color(crate::theme::palette().ink_muted))
                .child(what.to_owned()),
        )
        .into_any_element()
}

fn textarea<V: 'static>(
    rows: usize,
    placeholder: &'static str,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Entity<TextareaState> {
    cx.new(|cx| {
        TextareaState::new(window, cx)
            .auto_grow(rows, 8)
            .placeholder(placeholder)
    })
}

fn bordered(child: impl IntoElement) -> Div {
    div()
        .rounded(px(theme::RADIUS_CONTROL))
        .border_1()
        .border_color(color(theme::palette().hairline_strong))
        .px(px(8.0))
        .py(px(4.0))
        .child(child)
}
use gpui_kit::Div;
