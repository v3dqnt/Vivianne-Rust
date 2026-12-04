//! The cards a reply can hold, drawn natively: passages it drew on, and a recommendation with its alternatives.

pub use vivianne_host::chat::cards::{chart, parse};
pub mod chart_card;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, IconName, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, FontWeight, SharedString, div, px};
use vivianne_ui_base::focus::Reachable as _;

use self::parse::{Choice, Context as Passages, Recommendation, confidence};
use super::ChatView;
use super::motion::reveal;
use crate::theme::{self, color};

/// What the person has done with a recommendation card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CardState {
    /// Which option is the recommended one now.
    pub selected: usize,
    pub open: bool,
    pub accepted: bool,
}

/// What accepting `choice` says to the agent.
#[must_use]
pub fn accepted(question: &str, choice: &Choice) -> String {
    format!("About \"{question}\": go with \"{}\".", choice.short)
}

fn card() -> gpui_kit::Div {
    div()
        .w_full()
        .max_w(px(520.0))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(theme::RADIUS_SURFACE))
        .border_1()
        .border_color(color(theme::palette().hairline))
        .bg(color(theme::palette().surface_1))
}

/// Three bars, filled up to `level`; the words beside it say the same.
fn meter(level: u8) -> gpui_kit::Div {
    let p = theme::palette();
    let tone = match level {
        0 => p.ink_subtle,
        1 | 2 => p.warning,
        _ => p.success,
    };
    div().flex().flex_none().gap(px(2.0)).children((0..3).map(|bar| {
        div().w(px(4.0)).h(px(10.0)).rounded(px(2.0)).bg(color(if bar < level { tone } else { p.hairline_strong }))
    }))
}

pub fn passages(id: &str, found: &Passages) -> AnyElement {
    let p = theme::palette();
    let heading = if found.title.is_empty() { "Passages used" } else { found.title.as_str() };
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(theme::rem(theme::TEXT_SM))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(heading.to_owned()))
                .child(div().px(px(6.0)).rounded(px(theme::RADIUS_TAB)).bg(color(p.surface_2)).text_color(color(p.ink_muted)).child(found.chunks.len().to_string())),
        )
        .children(found.chunks.iter().enumerate().map(|(at, chunk)| {
            card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(12.0))
                        .py(px(8.0))
                        .border_b_1()
                        .border_color(color(p.hairline))
                        .text_size(theme::rem(theme::TEXT_SM))
                        .child(div().flex_1().min_w_0().child(vivianne_ui_base::tip::clipped(format!("{id}-title-{at}"), chunk.title.clone()).font_weight(FontWeight::MEDIUM)))
                        .child(div().flex_none().text_color(color(p.ink_subtle)).child(vivianne_ui_base::text::plural(chunk.body.chars().count() as u64, "character", "characters"))),
                )
                .child(div().px(px(12.0)).py(px(8.0)).text_size(theme::rem(theme::TEXT_SM)).line_height(gpui_kit::relative(1.6)).text_color(color(p.ink_muted)).child(chunk.body.clone()))
                .when(!chunk.source.is_empty(), |c| {
                    c.child(
                        div().flex().px(px(12.0)).pb(px(10.0)).child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .px(px(10.0))
                                .py(px(3.0))
                                .rounded_full()
                                .bg(color(p.surface_2))
                                .text_size(theme::rem(theme::TEXT_XS))
                                .text_color(color(p.ink_muted))
                                .child(Icon::new(IconName::File).size_3())
                                .child(chunk.source.clone()),
                        ),
                    )
                })
        }))
        .into_any_element()
}

pub fn recommendation(id: &str, found: &Recommendation, state: CardState, cx: &mut Context<ChatView>) -> AnyElement {
    let p = theme::palette();
    let selected = state.selected.min(found.options.len().saturating_sub(1));
    let Some(active) = found.options.get(selected) else { return div().into_any_element() };
    let said = if active.body.is_empty() { active.short.clone() } else { active.body.clone() };
    let others = found.options.iter().enumerate().filter(|(at, _)| *at != selected).map(|(at, option)| {
        let id = id.to_owned();
        div()
            .id(SharedString::from(format!("{id}-option-{at}")))
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(10.0))
            .py(px(7.0))
            .rounded(px(theme::RADIUS_CONTROL))
            .cursor_pointer()
            .hover(|style| style.bg(color(theme::palette().surface_2)))
            .active(theme::pressed)
            .reachable_list()
            .on_click(cx.listener(move |chat, _, _, cx| {
                let held = chat.cards.entry(id.clone()).or_default();
                held.selected = at;
                held.accepted = false;
                chat.remeasure(None, cx);
            }))
            .child(meter(option.confidence))
            .child(div().flex_1().min_w_0().truncate().child(option.short.clone()))
            .child(div().flex_none().text_size(theme::rem(theme::TEXT_XS)).text_color(color(p.ink_subtle)).child(confidence(option.confidence)))
    });
    let drawer = div()
        .flex()
        .flex_col()
        .px(px(6.0))
        .py(px(6.0))
        .border_t_1()
        .border_color(color(p.hairline))
        .text_size(theme::rem(theme::TEXT_SM))
        .child(div().px(px(8.0)).pb(px(2.0)).text_size(theme::rem(theme::TEXT_XS)).text_color(color(p.ink_subtle)).child("Other options"))
        .children(others);
    let toggle = id.to_owned();
    let accept = id.to_owned();
    let message = accepted(&found.question, active);
    let rows = u16::try_from(found.options.len()).unwrap_or(u16::MAX);
    card()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .px(px(14.0))
                .py(px(12.0))
                .child(div().font_weight(FontWeight::MEDIUM).child(found.question.clone()))
                .child(div().text_size(theme::rem(theme::TEXT_SM)).line_height(gpui_kit::relative(1.6)).text_color(color(p.ink_muted)).child(said)),
        )
        .when(state.open && found.options.len() > 1, |c| c.child(reveal(format!("{id}-drawer"), drawer, f32::from(rows) * 40.0 + 40.0)))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .px(px(14.0))
                .py(px(10.0))
                .border_t_1()
                .border_color(color(p.hairline))
                .child(div().flex().items_center().gap(px(8.0)).text_size(theme::rem(theme::TEXT_SM)).text_color(color(p.ink_muted)).child(meter(active.confidence)).child(confidence(active.confidence)))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .when(found.options.len() > 1, |row| {
                            row.child(Button::new(SharedString::from(format!("{toggle}-more"))).ghost().small().label("Alternatives").selected(state.open).on_click(cx.listener(move |chat, _, _, cx| {
                                let held = chat.cards.entry(toggle.clone()).or_default();
                                held.open = !held.open;
                                let opening = held.open;
                                chat.animate(None, toggle.clone(), opening, cx);
                                cx.notify();
                            })))
                        })
                        .child(Button::new(SharedString::from(format!("{accept}-accept"))).primary().small().label(if state.accepted { "Accepted" } else { "Accept" }).on_click(cx.listener(move |chat, _, window, cx| {
                            let held = chat.cards.entry(accept.clone()).or_default();
                            if held.accepted {
                                return;
                            }
                            held.accepted = true;
                            chat.ask(&message, window, cx);
                        }))),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepting_names_the_question_and_the_choice() {
        let choice = Choice { short: "Reorder now".into(), body: String::new(), confidence: 3 };
        assert_eq!(accepted("Restock?", &choice), "About \"Restock?\": go with \"Reorder now\".");
    }
}
