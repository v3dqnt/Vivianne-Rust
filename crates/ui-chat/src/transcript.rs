//! Draws transcript items. Replies are markdown, rendered by Kit's `TextView`;
//! tool calls get their own views (see `toolcalls`).

use std::collections::HashSet;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, SharedString, div, px, relative};

use super::ChatView;
use super::items::{Item, NoticeKind};
use super::toolcalls;
use crate::theme::{self, color};

pub fn render_item(
    index: usize,
    item: &Item,
    folded: &HashSet<String>,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    match item {
        Item::User(text) => super::masked::said(index, text, folded, user, cx),
        Item::Assistant(text) => assistant_with_quote(index, text, cx),
        // A tool call shows one line until it is opened; a failure shows its output, since that is what to read.
        Item::Tool(tool) => {
            toolcalls::render(tool, !folded.contains(&tool.id) && !tool.is_error, cx)
        }
        Item::Approval { id, title, answer } => approval(id, title, *answer, cx),
        Item::Notice(text) => notice(NoticeKind::Info, text),
        Item::Alert(kind, text) => notice(*kind, text),
    }
}

/// A coding agent asking before it acts: Allow and Deny until answered, then what was chosen.
fn approval(id: &str, title: &str, answer: Option<bool>, cx: &mut Context<ChatView>) -> AnyElement {
    let card = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .pl(px(14.0))
        .pr(px(12.0))
        .py(px(12.0))
        .rounded(px(theme::RADIUS_SURFACE))
        .border_1()
        .border_color(color(theme::palette().hairline_strong))
        .border_l_2()
        .bg(color(theme::palette().surface_1))
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .text_color(color(theme::palette().warning))
                .child("Needs your approval"),
        )
        .child(
            div()
                .font_family(theme::MONO)
                .text_size(px(theme::TEXT_SM))
                .child(title.to_owned()),
        );
    let card = card.border_color(color(if answer.is_none() {
        theme::palette().warning
    } else {
        theme::palette().hairline_strong
    }));
    match answer {
        Some(true) => card
            .child(
                div()
                    .text_color(color(theme::palette().ink_muted))
                    .child("Allowed."),
            )
            .into_any_element(),
        Some(false) => card
            .child(
                div()
                    .text_color(color(theme::palette().ink_muted))
                    .child("Denied."),
            )
            .into_any_element(),
        None => {
            let (allow_id, deny_id) = (id.to_owned(), id.to_owned());
            card.child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        Button::new(SharedString::from(format!("allow-{id}")))
                            .label("Allow")
                            .primary()
                            .small()
                            .on_click(cx.listener(move |chat, _event, _window, cx| {
                                chat.answer_approval(&allow_id, true, cx)
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("deny-{id}")))
                            .label("Deny")
                            .small()
                            .on_click(cx.listener(move |chat, _event, _window, cx| {
                                chat.answer_approval(&deny_id, false, cx)
                            })),
                    ),
            )
            .into_any_element()
        }
    }
}

/// What you said: a quiet bubble on the right, so the two sides of the conversation are told apart at a glance
/// without the accent colour on every message.
fn user(text: &str) -> AnyElement {
    let split = vivianne_runtime::quotes::split(text);
    let body = if split.quotes.is_empty() {
        text.to_owned()
    } else {
        split.body
    };
    div()
        .flex()
        .justify_end()
        .pt(px(6.0))
        .child(
            div()
                .max_w(relative(0.8))
                .px(px(14.0))
                .py(px(9.0))
                .rounded(px(theme::RADIUS_SURFACE))
                .bg(color(theme::palette().surface_2))
                .text_color(color(theme::palette().ink))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .children(split.quotes.into_iter().map(|quoted| {
                    div()
                        .pl(px(8.0))
                        .border_l_2()
                        .border_color(color(theme::palette().accent))
                        .text_size(px(theme::TEXT_SM))
                        .text_color(color(theme::palette().ink_muted))
                        .max_h(px(72.0))
                        .overflow_hidden()
                        .child(quoted)
                }))
                .when(!body.is_empty(), |bubble| bubble.child(body)),
        )
        .into_any_element()
}

/// Something the app says that is not part of the conversation: a small centred line between hairlines, so it
/// reads as a marker in the thread and is never mistaken for what the assistant wrote. A problem or a warning also
/// has an icon and a leading word, so its severity is not told by colour alone.
fn notice(kind: NoticeKind, text: &str) -> AnyElement {
    let hue = match kind {
        NoticeKind::Error => theme::palette().danger,
        NoticeKind::Warning => theme::palette().warning,
        NoticeKind::Info => theme::palette().ink_muted,
    };
    let icon = match kind {
        NoticeKind::Error => Some(IconName::CircleX),
        NoticeKind::Warning => Some(IconName::TriangleAlert),
        NoticeKind::Info => None,
    };
    let rule = || {
        div()
            .flex_1()
            .h(px(1.0))
            .bg(color(theme::palette().hairline))
    };
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(rule())
        .child(
            div()
                .max_w(relative(0.8))
                .flex()
                .items_start()
                .gap(px(6.0))
                .text_size(px(theme::TEXT_SM))
                .text_color(color(hue))
                .children(icon.map(|name| Icon::new(name).size(px(14.0)).flex_none()))
                .child(match kind.label() {
                    Some(word) => format!("{word}: {text}"),
                    None => text.to_owned(),
                }),
        )
        .child(rule())
        .into_any_element()
}

/// A reply with a quiet "Quote" under it, which puts the reply into the composer as a Markdown blockquote.
fn assistant_with_quote(index: usize, text: &str, cx: &mut Context<ChatView>) -> AnyElement {
    let reply = assistant(index, text);
    if text.trim().is_empty() {
        return reply;
    }
    let quoted = text.to_owned();
    let quote = Button::new(SharedString::from(format!("quote-{index}")))
        .icon(IconName::Undo2)
        .ghost()
        .small()
        .tooltip("Reply with this quoted")
        .on_click(cx.listener(move |chat, _event, window, cx| {
            chat.quote_into_composer(&quoted, window, cx)
        }));
    under(reply, quote.into_any_element()).into_any_element()
}

/// A reply with something small under it, at its left. The reply is held to the column's width: left to size itself
/// it takes the width of its longest line and runs off the window, so only the small thing's row is left-aligned.
fn under(reply: AnyElement, small: AnyElement) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(reply)
        .child(div().flex().child(small))
}

fn assistant(index: usize, text: &str) -> AnyElement {
    TextView::markdown(
        SharedString::from(format!("reply-{index}")),
        text.to_owned(),
    )
    .selectable(true)
    .stream_fade(true)
    .into_any_element()
}

#[cfg(test)]
mod layout_tests {
    use gpui::TestAppContext;
    use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
    use gpui_kit::{Entity, Render, StyleRefinement, Window};

    use super::*;

    const REPLY: &str = "## 7. Data exfiltration vectors\n\n- **Memory:** `memory/` is a local vector store; \
        `defense.rs` exists for prompt-injection hardening. Verify `defense.rs` sanitizes tool results fed back \
        to the model before they are used anywhere else at all.\n\n---\n\n| # | Issue |\n|---|---|\n| 1 | \
        `runs_without_asking` auto-approval bypasses thread permission mode (incl. Plan) |\n\n**Bottom line:** \
        the architecture is security-conscious (fail-closed approvals, owner-only creds, local-first telemetry, \
        isolated browser). The two findings worth fixing are listed first.";

    struct Chat {
        scroller: Entity<MessageScrollerState>,
    }

    impl Render for Chat {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row = StyleRefinement::default()
                .max_w(px(theme::COLUMN_MAX))
                .mx_auto()
                .pb(px(theme::GAP));
            let list = StyleRefinement::default().px(px(theme::SIDE_PAD));
            div().size_full().flex().flex_col().child(
                div().flex_1().min_h_0().child(
                    MessageScroller::new("messages", self.scroller.clone(), |_, _, _| {
                        div().debug_selector(|| "row".to_owned()).child(
                            under(
                                div()
                                    .debug_selector(|| "reply".to_owned())
                                    .child(assistant(0, REPLY))
                                    .into_any_element(),
                                div().size(px(10.0)).into_any_element(),
                            )
                            .into_any_element(),
                        )
                    })
                    .with_row_style(row)
                    .with_list_style(list),
                ),
            )
        }
    }

    #[gpui::test]
    fn a_long_reply_wraps_inside_the_column(cx: &mut TestAppContext) {
        cx.update(gpui_kit::component::init);
        let (_view, cx) = cx.add_window_view(|_, cx| Chat {
            scroller: cx.new(|cx| MessageScrollerState::new(1, cx)),
        });
        // The markdown is parsed after the first drawing, so it is drawn again.
        for _ in 0..3 {
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(1));
            cx.run_until_parked();
            cx.update(|window, _| window.refresh());
        }
        cx.run_until_parked();
        let row = cx.debug_bounds("row").expect("drawn");
        let reply = cx.debug_bounds("reply").expect("drawn");
        assert!(reply.size.height > px(60.0), "parsed: {reply:?}");
        assert!(reply.size.width <= row.size.width, "{reply:?} in {row:?}");
        assert!(row.size.width <= px(theme::COLUMN_MAX), "{row:?}");
    }
}
