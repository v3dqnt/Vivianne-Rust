//! How replies are set: the reading measure, the line height, and the markdown elements. One place, so every message
//! reads the same.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{TextView, TextViewStyle};
use gpui_kit::prelude::*;
use gpui_kit::{App, HighlightStyle, Overflow, SharedString, StyleRefinement, px, rems};

use crate::theme::{self, color};

/// Body text of the conversation, in pixels.
pub const BODY: f32 = theme::TEXT_BASE;
/// Line height as a share of the size: loose enough to read long replies, tight enough to scan.
pub const LEADING: f32 = 1.65;

/// A heading's size over the body, by level: a clear step for the first two, then weight alone.
#[must_use]
pub fn heading(level: u8) -> f32 {
    match level {
        1 => BODY * 1.45,
        2 => BODY * 1.25,
        3 => BODY * 1.1,
        _ => BODY,
    }
}

fn style(cx: &App) -> TextViewStyle {
    let p = theme::palette();
    let mut code = StyleRefinement::default()
        .rounded(px(theme::RADIUS_SURFACE))
        .bg(color(p.recess))
        .px(px(14.0))
        .py(px(12.0))
        .text_size(theme::rem(13.0))
        .max_h(px(420.0));
    code.overflow.y = Some(Overflow::Scroll);
    // A narrow column scrolls a wide table instead of crushing it.
    let mut table = StyleRefinement::default().rounded(px(theme::RADIUS_CONTROL));
    table.overflow.x = Some(Overflow::Scroll);
    let mut style = TextViewStyle::default()
        .paragraph_gap(rems(0.85))
        .heading_font_size(|level, _| {
            px(heading(level) * vivianne_ui_base::appearance::get().scale())
        })
        .code_block(code)
        .table(table)
        .table_head(StyleRefinement::default().bg(color(p.surface_2)).text_size(theme::rem(theme::TEXT_SM)))
        .table_cell(StyleRefinement::default().px(px(10.0)).py(px(6.0)))
        // Inline code reads as a chip: its own fill, in the ink colour.
        .inline_code(HighlightStyle { background_color: Some(color(p.surface_3).into()), color: Some(color(p.ink).into()), ..HighlightStyle::default() });
    style.highlight_theme = cx.theme().highlight_theme.clone();
    style.is_dark = p.dark;
    style
}

/// A reply, or any markdown of the conversation.
#[must_use]
pub fn markdown(id: impl Into<SharedString>, text: &str, cx: &App) -> TextView {
    TextView::markdown(id.into(), text.to_owned()).style(style(cx)).selectable(true).stream_fade(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_step_down_to_the_body_and_never_under_it() {
        assert!(heading(1) > heading(2) && heading(2) > heading(3) && heading(3) > heading(4));
        assert!((heading(4) - BODY).abs() < f32::EPSILON && (heading(6) - BODY).abs() < f32::EPSILON);
    }
}
