//! The two sides of the conversation, each message by whose words it holds, with what can be done with it, and a
//! plan shown with its approval right under it.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, FontWeight, SharedString, Window, div, px, relative};

use super::ChatView;
use super::cards::{self, parse::Part};
use super::typeset;
use super::voice::{self, Voice};
use crate::theme::{self, color};

/// A framed message that is not the person's: a coloured edge, an icon and a heading that says whose it is.
fn from(hue: u32, icon: IconName, heading: String, body: AnyElement) -> Div {
    let p = theme::palette();
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .px(px(14.0))
        .py(px(12.0))
        .rounded(px(theme::RADIUS_SURFACE))
        .bg(color(p.surface_1))
        .border_1()
        .border_color(color(p.hairline))
        .border_l_2()
        .border_color(color(hue))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(theme::rem(theme::TEXT_SM))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color(hue))
                .child(Icon::new(icon).size_4())
                .child(heading),
        )
        .child(body)
}

fn own(text: &str) -> AnyElement {
    let p = theme::palette();
    let split = vivianne_runtime::quotes::split(text);
    let body = if split.quotes.is_empty() { text.to_owned() } else { split.body };
    div()
        .flex()
        .justify_end()
        .child(
            div()
                .max_w(relative(0.78))
                .px(px(16.0))
                .py(px(10.0))
                .rounded(px(theme::RADIUS_COMPOSER))
                .bg(color(p.surface_2))
                .line_height(relative(typeset::LEADING))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .children(split.quotes.into_iter().map(|quoted| {
                    div()
                        .pl(px(10.0))
                        .border_l_2()
                        .border_color(color(p.accent))
                        .text_size(theme::rem(theme::TEXT_SM))
                        .text_color(color(p.ink_muted))
                        .max_h(px(72.0))
                        .overflow_hidden()
                        .child(quoted)
                }))
                .when(!body.is_empty(), |bubble| bubble.child(body)),
        )
        .into_any_element()
}

/// What stands in the person's place at `index`.
pub fn said(index: usize, text: &str, cx: &gpui_kit::App) -> AnyElement {
    let p = theme::palette();
    match voice::of(text) {
        Voice::You => own(text),
        Voice::Review { by, number } => from(
            p.accent_text,
            IconName::Eye,
            format!("Review of pull request #{number} by {by}"),
            typeset::markdown(format!("review-{index}"), text.split_once('\n').map_or("", |(_, rest)| rest), cx).into_any_element(),
        )
        .into_any_element(),
        Voice::App(note) => from(p.ink_muted, IconName::Info, "Note to the agent".to_owned(), div().text_size(theme::rem(theme::TEXT_SM)).text_color(color(p.ink_muted)).child(note.to_owned()).into_any_element())
            .into_any_element(),
    }
}

/// A reply: its text and any cards it holds.
pub fn reply(index: usize, text: &str, chat_cards: &std::collections::HashMap<String, cards::CardState>, cx: &mut Context<ChatView>) -> AnyElement {
    let parts = cards::parse::parts_for(text, vivianne_ui_base::appearance::get().visuals);
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .line_height(relative(typeset::LEADING))
        .children(parts.iter().enumerate().map(|(at, part)| {
            let id = format!("reply-{index}-{at}");
            match part {
                Part::Text(words) => typeset::markdown(id, words, cx).into_any_element(),
                Part::Context(found) => cards::passages(&id, found),
                Part::Recommendation(found) => cards::recommendation(&id, found, chat_cards.get(&id).copied().unwrap_or_default(), cx),
                Part::Chart(found) => cards::chart_card::draw(&id, found),
            }
        }))
        .into_any_element()
}

/// A finished plan: framed, named, with its approval under it.
pub fn plan(body: AnyElement, cx: &mut Context<ChatView>) -> AnyElement {
    let p = theme::palette();
    from(p.warning, IconName::File, "Plan, waiting for your approval".to_owned(), body)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .pt(px(4.0))
                .child(Button::new("plan-approve").primary().small().label("Approve and carry it out").on_click(cx.listener(|chat, _e, window, cx| chat.approve_plan(window, cx))))
                .child(Button::new("plan-more").ghost().small().label("Keep planning").on_click(cx.listener(|chat, _e, window, cx| chat.keep_planning(window, cx))))
                .child(div().text_size(theme::rem(theme::TEXT_XS)).text_color(color(p.ink_subtle)).child("Nothing has been changed yet.")),
        )
        .into_any_element()
}

/// The quiet row under a message: copy it, quote it, or go back to before it.
pub fn actions(index: usize, from_person: bool, quote: Option<String>, cx: &mut Context<ChatView>) -> AnyElement {
    let button = |name: &str, icon: IconName, tip: &'static str| Button::new(SharedString::from(format!("{name}-{index}"))).icon(icon).ghost().xsmall().tooltip(tip);
    div()
        .flex()
        .gap(px(2.0))
        .when(from_person, |row| row.justify_end())
        .child(button("copy", IconName::Copy, "Copy this message").on_click(cx.listener(move |chat, _e, _w, cx| chat.copy_message(index, cx))))
        .children(quote.map(|quoted| button("quote", IconName::Undo2, "Reply with this quoted").on_click(cx.listener(move |chat, _e, window: &mut Window, cx| chat.quote_into_composer(&quoted, window, cx)))))
        .when(from_person, |row| {
            row.child(button("rewind", IconName::Undo, "Go back to before this message: conversation and files").on_click(cx.listener(move |chat, _e, window, cx| chat.ask_rewind(index, window, cx))))
        })
        .into_any_element()
}
