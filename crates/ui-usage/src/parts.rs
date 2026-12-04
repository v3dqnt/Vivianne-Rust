//! Shapes the sections of the page share: a titled card, a figure with its name, a bar of a share, a table.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::prelude::*;
use gpui_kit::{Div, FontWeight, IntoElement, SharedString, Styled, div, px, relative};

use crate::theme::{self, color};

pub fn card() -> Div {
    v_flex()
        .gap(px(12.0))
        .p(px(18.0))
        .rounded(px(theme::RADIUS_SURFACE))
        .bg(color(theme::palette().surface_1))
}

pub fn title(text: &'static str) -> Div {
    div()
        .text_size(theme::rem(theme::TEXT_LG))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color(theme::palette().ink))
        .child(text)
}

pub fn note(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(theme::rem(theme::TEXT_XS))
        .text_color(color(theme::palette().ink_muted))
        .child(text.into())
}

/// A figure under its name.
pub fn figure(label: &'static str, value: String) -> Div {
    v_flex()
        .flex_1()
        .min_w(px(120.0))
        .gap(px(4.0))
        .child(note(label))
        .child(
            div()
                .font_family(theme::MONO)
                .text_size(theme::rem(theme::TEXT_LG))
                .font_weight(FontWeight::MEDIUM)
                .text_color(color(theme::palette().ink))
                .child(value),
        )
}

/// A thin bar filled to `share` (0 to 1).
pub fn bar(share: f32) -> impl IntoElement {
    div()
        .h(px(5.0))
        .w_full()
        .rounded_full()
        .bg(color(theme::palette().surface_2))
        .child(
            div()
                .h_full()
                .w(relative(share.clamp(0.0, 1.0)))
                .rounded_full()
                .bg(color(theme::palette().accent)),
        )
}

/// A label with its value to the right of it.
pub fn line(label: &'static str, value: String) -> Div {
    h_flex()
        .gap_3()
        .items_baseline()
        .child(note(label).w(px(100.0)).flex_none())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(theme::rem(theme::TEXT_SM))
                .text_color(color(theme::palette().ink))
                .child(value),
        )
}

/// A table whose first column is the name of the row and the rest figures, set to the right.
pub fn table(label: &'static str, headers: &[&'static str], rows: Vec<Vec<String>>) -> Table {
    let wide = |column: usize| if column == 0 { 3.4 } else { 1.0 };
    let head = TableRow::new().children(headers.iter().enumerate().map(|(i, name)| {
        let mut head = TableHead::new().min_w_0().child(*name);
        let style = head.style();
        style.flex_grow = Some(wide(i));
        style.flex_basis = Some(px(0.0).into());
        if i == 0 { head } else { head.text_right() }
    }));
    let body = TableBody::new().children(rows.into_iter().map(|row| {
        TableRow::new().children(row.into_iter().enumerate().map(|(i, value)| {
            let text = div().w_full().truncate().child(value);
            // The cell's own alignment moves nothing once the text fills it, so the text is set right itself.
            let text = if i == 0 { text } else { text.text_right() };
            let mut cell = TableCell::new().min_w_0().child(text);
            let style = cell.style();
            style.flex_grow = Some(wide(i));
            style.flex_basis = Some(px(0.0).into());
            if i == 0 { cell } else { cell.text_right() }
        }))
    }));
    // On the card's own ground, with headings that can be read.
    let ground = color(theme::palette().surface_1);
    Table::new()
        .accessibility_label(label)
        .text_size(theme::rem(theme::TEXT_XS))
        .bg(ground)
        .child(
            TableHeader::new()
                .bg(ground)
                .text_color(color(theme::palette().ink_muted))
                .child(head),
        )
        .child(body)
}
