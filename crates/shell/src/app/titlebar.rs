//! The title bar: the sidebar button on the left; exporting and the side panel on the right.

use gpui_kit::base::Selectable as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{IconName, Sizable as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, div, px};

use super::{AppView, Page};
use crate::theme::{self, color};

pub fn render(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    TitleBar::new()
        .border_b_1()
        .border_color(color(theme::palette().hairline))
        .bg(color(theme::palette().canvas))
        .child(
            div()
                .flex()
                .flex_1()
                .items_center()
                .gap(px(6.0))
                .child(
                    // `occlude`: the bar is a window-drag zone; this keeps clicks for us.
                    div().occlude().child(
                        Button::new("toggle-sidebar")
                            .ghost()
                            .small()
                            .icon(IconName::PanelLeft)
                            .tooltip("Show or hide the sidebar")
                            .selected(app.sidebar_open)
                            .on_click(cx.listener(|app, _, _, cx| app.toggle_sidebar(cx))),
                    ),
                )
                .child(
                    div()
                        .pl(px(4.0))
                        .text_size(px(theme::TEXT_SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color(theme::palette().ink_subtle))
                        .child("Vivianne"),
                )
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
        })
        .child(
            Button::new("toggle-rail")
                .ghost()
                .small()
                .icon(IconName::PanelRight)
                .tooltip("Show or hide the side panel")
                .selected(app.rail_open)
                .on_click(cx.listener(|app, _event, _window, cx| app.toggle_rail(cx))),
        )
}
