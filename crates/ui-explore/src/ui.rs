//! The shapes the Explore pages are drawn with: Kit's group box, tag, alert, empty state, avatar and spinner. Only
//! the clickable row is ours (Kit's list needs its own state).

use gpui_kit::component::Sizable as _;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::avatar::Avatar;
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariants as _};
use gpui_kit::component::Size;
use gpui_kit::component::tag::Tag;
use gpui_kit::prelude::*;
use gpui_kit::{Div, SharedString, Stateful, div, px};

use crate::theme::{self, color};

/// A block of related things.
pub fn card() -> GroupBox {
    GroupBox::new().fill()
}

/// A line that can be clicked, lifting under the pointer.
pub fn row(id: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(14.0))
        .py(px(9.0))
        .rounded(px(theme::RADIUS_CONTROL))
        .bg(color(theme::palette().surface_1))
        .hover(|style| style.bg(color(theme::palette().surface_2)))
        .active(crate::theme::pressed)
}

/// A small fact: a category, a tag, a role.
pub fn chip(text: impl Into<SharedString>) -> Tag {
    Tag::secondary().small().child(text.into())
}

/// A state that wants noticing.
pub fn warning_chip(text: impl Into<SharedString>) -> Tag {
    Tag::warning().small().child(text.into())
}

pub fn problem(text: impl Into<SharedString>) -> Alert {
    Alert::error("explore-problem", text.into().to_string())
}

pub fn done(text: impl Into<SharedString>) -> Alert {
    Alert::success("explore-done", text.into().to_string())
}

/// Nothing to show, and what to do about it.
pub fn nothing(heading: impl Into<SharedString>, hint: impl Into<SharedString>) -> Empty {
    Empty::new().header(
        EmptyHeader::new()
            .title(EmptyTitle::new().child(heading.into()))
            .description(EmptyDescription::new().child(hint.into())),
    )
}

pub fn loading(text: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(vivianne_ui_base::motion::spinner(Size::Small, None))
        .child(muted(text))
}

pub fn avatar(name: impl Into<SharedString>) -> Avatar {
    Avatar::new().name(name.into()).small()
}

pub fn muted(text: impl Into<SharedString>) -> Div {
    div()
        .whitespace_normal()
        .text_color(color(theme::palette().ink_muted))
        .child(text.into())
}

pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(theme::rem(theme::TEXT_XS))
        .text_color(color(theme::palette().ink_subtle))
        .child(text.into())
}

/// A label and what it names, kept together: a card spaces its children widely.
pub fn field(name: impl Into<SharedString>, what: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(label(name))
        .child(what)
}

pub fn title(text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_size(theme::rem(theme::TEXT_LG))
        .text_color(color(theme::palette().ink))
        .child(text.into())
}

/// A person by name where one is known. Names are not unique, so the end of the id is always beside it.
pub fn person(user: &str, name: Option<&str>) -> String {
    let tail: String = {
        let mut end: Vec<char> = user.chars().rev().take(6).collect();
        end.reverse();
        end.into_iter().collect()
    };
    match name {
        Some(name) => format!("{name} · …{tail}"),
        None if user.chars().count() > 16 => format!("member …{tail}"),
        None => user.to_owned(),
    }
}
