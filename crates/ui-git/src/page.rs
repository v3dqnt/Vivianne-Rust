//! The shapes of the Issues and Reviews pages: the head over a list, a state, a label, a person, a card and a
//! comment. GitHub's text is written by strangers: names and titles are drawn as plain text.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{Icon, IconName, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, ClickEvent, Div, FontWeight, Rgba, SharedString, Window, div, px};

use crate::theme::{self, color};

/// A label's colour from GitHub's six hex digits.
pub fn label_color(hex: &str) -> Option<u32> {
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(hex, 16).ok())
        .flatten()
}

fn tint(hex: u32, alpha: f32) -> Rgba {
    Rgba {
        a: alpha,
        ..color(hex)
    }
}

/// A label in its own colour, as a tint with a dot, so any colour stays readable.
pub fn label(name: &str, hex: &str) -> Div {
    let hue = label_color(hex).unwrap_or(theme::palette().ink_subtle);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.0))
        .px(px(7.0))
        .rounded_full()
        .bg(tint(hue, 0.16))
        .text_size(theme::rem(11.0))
        .text_color(color(theme::palette().ink_muted))
        .child(div().size(px(6.0)).rounded_full().bg(color(hue)))
        .child(name.to_owned())
}

/// Open, merged, closed or draft, with its picture.
pub fn state(said: &'static str, icon: &'static str, hue: u32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.0))
        .px(px(9.0))
        .py(px(2.0))
        .rounded_full()
        .bg(tint(hue, 0.16))
        .text_size(theme::rem(theme::TEXT_XS))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color(hue))
        .child(
            Icon::empty()
                .path(icon)
                .size(px(13.0))
                .text_color(color(hue)),
        )
        .child(said)
}

/// A person, by the first letter of their name.
pub fn avatar(name: &str) -> Div {
    let letter = vivianne_ui_base::text::initial(name);
    div()
        .size(px(20.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(color(theme::palette().surface_3))
        .text_size(theme::rem(10.0))
        .font_weight(FontWeight::BOLD)
        .child(letter)
}

/// The line over a list: what it is, whose repository, Open or Closed, and Refresh.
pub fn list_head(
    title: &'static str,
    repository: Option<&str>,
    // Why the repository is not known, when the lookup failed: said in words, so it is not read as "no repository".
    lookup_error: Option<&str>,
    closed: bool,
    pick: impl Fn(bool, &mut Window, &mut App) + Clone + 'static,
    refresh: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let choice = |id: &'static str, said: &'static str, this: bool| {
        let pick = pick.clone();
        Button::new(id)
            .ghost()
            .xsmall()
            .label(said)
            .selected(closed == this)
            .on_click(move |_, window, cx| pick(this, window, cx))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .px(px(14.0))
        .pt(px(10.0))
        .pb(px(8.0))
        .border_b_1()
        .border_color(color(theme::palette().hairline))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(theme::label(title))
                        .children(repository.map(|name| {
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name.to_owned())
                        }))
                        .children(lookup_error.map(|why| {
                            div()
                                .text_size(theme::rem(theme::TEXT_SM))
                                .text_color(color(theme::palette().danger))
                                .child(format!("Error: {why}"))
                        })),
                )
                .child(
                    Button::new("list-refresh")
                        .ghost()
                        .xsmall()
                        .icon(Icon::empty().path("icons/refresh-cw.svg"))
                        .tooltip("Read it from GitHub again")
                        .on_click(refresh),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(2.0))
                .child(choice("list-open", "Open", false))
                .child(choice("list-closed", "Closed", true)),
        )
}

/// A quiet picture and a line, in the middle of an empty side.
pub fn empty(icon: &'static str, said: impl Into<SharedString>) -> AnyElement {
    div()
        .size_full()
        .min_h(px(240.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .child(
            Icon::empty()
                .path(icon)
                .size(px(32.0))
                .text_color(color(theme::palette().ink_subtle)),
        )
        .child(
            div()
                .text_size(theme::rem(theme::TEXT_SM))
                .text_color(color(theme::palette().ink_muted))
                .child(said.into()),
        )
        .into_any_element()
}

/// A bordered block with a titled strip over it.
pub fn card(head: impl IntoElement, body: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(theme::RADIUS_SURFACE))
        .border_1()
        .border_color(color(theme::palette().hairline))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(12.0))
                .py(px(7.0))
                .bg(color(theme::palette().surface_1))
                .border_b_1()
                .border_color(color(theme::palette().hairline))
                .text_size(theme::rem(theme::TEXT_SM))
                .child(head),
        )
        .child(div().px(px(12.0)).py(px(10.0)).child(body))
}

/// What a person wrote, under their name and when.
pub fn comment(id: impl Into<SharedString>, who: &str, when: &str, text: &str) -> Div {
    let said = if text.trim().is_empty() {
        div()
            .text_color(color(theme::palette().ink_subtle))
            .child("No description.")
            .into_any_element()
    } else {
        div()
            .text_size(theme::rem(13.0))
            .child(TextView::markdown(id.into(), text.to_owned()).selectable(true))
            .into_any_element()
    };
    card(
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(avatar(who))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(who.to_owned()),
            )
            .child(
                div()
                    .text_color(color(theme::palette().ink_subtle))
                    .child(when.to_owned()),
            ),
        said,
    )
}

/// The head of what is open: its title and number, then a line of facts, then what can be done.
pub fn title(
    name: &str,
    number: i64,
    facts: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    url: &str,
) -> Div {
    let url = url.to_owned();
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(theme::rem(theme::TEXT_LG))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{name}  #{number}")),
                )
                .when(!url.is_empty(), |row| {
                    row.child(
                        Button::new("open-on-github")
                            .ghost()
                            .xsmall()
                            .icon(IconName::ExternalLink)
                            .tooltip("Open on GitHub")
                            .on_click(move |_, _, cx| cx.open_url(&url)),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .text_size(theme::rem(theme::TEXT_SM))
                .text_color(color(theme::palette().ink_muted))
                .children(facts),
        )
        .when(!actions.is_empty(), |head| {
            head.child(div().flex().flex_wrap().gap(px(8.0)).children(actions))
        })
}

/// The reading column what is open sits in.
pub fn column() -> Div {
    div()
        .w_full()
        .max_w(px(880.0))
        .min_w_0()
        .mx_auto()
        .px(px(24.0))
        .py(px(20.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
}

#[cfg(test)]
mod tests {
    use super::label_color;

    #[test]
    fn only_six_hex_digits_are_a_labels_colour() {
        assert_eq!(label_color("d73a4a"), Some(0x00d7_3a4a));
        for bad in ["", "fff", "#d73a4a", "zzzzzz", "d73a4a00"] {
            assert_eq!(label_color(bad), None, "{bad}");
        }
    }
}
