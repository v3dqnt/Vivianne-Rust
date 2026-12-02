//! The strip over the page, in place of a header bar: the page's name on the left; exporting, the side panel and
//! the window controls on the right. It is the page's own colour with no line under it.

use gpui_kit::base::Selectable as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{IconName, Sizable as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, div, px};

use super::{AppView, Page};
use crate::theme::{self, color};

/// What the strip calls the page; a chat and Home name themselves.
fn page_name(page: Page) -> Option<&'static str> {
    match page {
        Page::Inbox => Some("Inbox"),
        Page::Issues => Some("Issues"),
        Page::Reviews => Some("Reviews"),
        Page::Home | Page::Git | Page::Pair | Page::Explore | Page::Thread(_) => None,
    }
}

pub fn render(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    let bar = TitleBar::new()
        .border_b_0()
        .bg(color(theme::palette().canvas));
    // Beside the sidebar there is nothing to keep clear of; without it, macOS's window buttons are here.
    let bar = if app.sidebar_open {
        bar.pl(px(12.0))
    } else {
        bar
    };
    bar.child(
        div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.0))
            .when(!app.sidebar_open, |row| {
                row.child(
                    // `occlude`: the strip is a window-drag zone; this keeps clicks for us.
                    div().occlude().child(super::sidebar::collapse_button(cx)),
                )
            })
            .children(page_name(app.page).map(|name| {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color(theme::palette().ink_muted))
                    .child(name)
            }))
            .child(div().flex_1())
            .child(actions(app, cx)),
    )
}

fn actions(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    div()
        .occlude()
        .flex()
        .items_center()
        .gap(px(2.0))
        .pr(px(8.0))
        .when(matches!(app.page, Page::Thread(_)), |bar| {
            let view = cx.entity();
            bar.child(
                Button::new("export-thread")
                    .ghost()
                    .small()
                    .icon(IconName::ExternalLink)
                    .tooltip("Export this conversation")
                    .dropdown_menu(move |menu, _window, _cx| {
                        let item = |label: &'static str, zip: bool| {
                            let view = view.clone();
                            PopupMenuItem::new(label).on_click(move |_event, window, cx| {
                                view.update(cx, |app, cx| app.export_thread(zip, window, cx));
                            })
                        };
                        menu.item(item("Export as Markdown…", false))
                            .item(item("Export with attachments (ZIP)…", true))
                    }),
            )
            .child(
                Button::new("toggle-rail")
                    .ghost()
                    .small()
                    .icon(IconName::PanelRight)
                    .tooltip("Show or hide the side panel")
                    .selected(app.rail_open)
                    .on_click(cx.listener(|app, _event, _window, cx| app.toggle_rail(cx))),
            )
        })
}
