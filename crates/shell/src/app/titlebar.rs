//! The strip over the page, in place of a header bar: the page's name on the left; the dev server, the terminal, the
//! conversation's menu and the window controls on the right. It is the page's own colour with no line under it.

use gpui_kit::base::Selectable as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Icon, IconName, Sizable as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, FontWeight, div, px};

use super::{AppView, Page};
use crate::theme::{self, color};

/// What the strip calls the page; a chat and Home name themselves.
fn page_name(page: Page) -> Option<&'static str> {
    match page {
        Page::Inbox => Some("Inbox"),
        Page::Issues => Some("Issues"),
        Page::Reviews => Some("Reviews"),
        Page::Files => Some("Changes"),
        Page::Trace(_) => Some("Trace"),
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
            .children(back_to_chat(app, cx))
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

fn back_to_chat(app: &AppView, cx: &mut Context<AppView>) -> Option<AnyElement> {
    let Page::Trace(index) = app.page else {
        return None;
    };
    Some(
        div()
            .occlude()
            .child(
                Button::new("trace-back")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowLeft)
                    .tooltip("Back to the chat")
                    .on_click(cx.listener(move |app, _, window, cx| {
                        app.open_thread(index, window, cx);
                    })),
            )
            .into_any_element(),
    )
}

/// Start, or the address and Stop. Only for a folder that has a dev server.
fn dev_server(app: &AppView, cx: &mut Context<AppView>) -> Vec<AnyElement> {
    use vivianne_tools::dev_server::{DEV_SERVERS, Status};
    let Some(command) = app.views.dev_command.clone() else {
        return Vec::new();
    };
    let status = DEV_SERVERS.status(&app.workspace.display().to_string());
    let switch = |label: &'static str, tooltip: String, cx: &mut Context<AppView>| {
        Button::new("dev-server")
            .ghost()
            .small()
            .label(label)
            .tooltip(tooltip)
            .on_click(cx.listener(|app, _, _, cx| app.toggle_dev_server(cx)))
            .into_any_element()
    };
    match status {
        Status::Stopped => vec![switch("Start dev server", command, cx)],
        Status::Crashed { error } => vec![switch("Dev server failed", error, cx)],
        Status::Starting => vec![switch("Stop dev server", "Starting…".to_owned(), cx)],
        Status::Running { url } => {
            let open = url.clone();
            vec![
                Button::new("dev-open")
                    .ghost()
                    .small()
                    .label(url)
                    .tooltip("Open in the browser")
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&open)))
                    .into_any_element(),
                switch("Stop", command, cx),
            ]
        }
    }
}

fn actions(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    let servers = dev_server(app, cx);
    div()
        .occlude()
        .flex()
        .items_center()
        .gap(px(2.0))
        .pr(px(8.0))
        .children(servers)
        .child(
            Button::new("toggle-terminal")
                .ghost()
                .small()
                .icon(Icon::empty().path("icons/square-terminal.svg"))
                .tooltip("Show or hide the terminal")
                .selected(app.terminal_open)
                .on_click(cx.listener(|app, _, window, cx| app.toggle_terminal(window, cx))),
        )
        .when_some(
            match app.page {
                Page::Thread(index) => Some(index),
                _ => None,
            },
            |bar, index| {
                let view = cx.entity();
                bar.child(
                    Button::new("conversation-menu")
                        .ghost()
                        .small()
                        .icon(IconName::Ellipsis)
                        .tooltip("This conversation")
                        .dropdown_menu(move |menu, _window, _cx| {
                            let item = |label: &'static str, zip: bool| {
                                let view = view.clone();
                                PopupMenuItem::new(label).on_click(move |_event, window, cx| {
                                    view.update(cx, |app, cx| app.export_thread(zip, window, cx));
                                })
                            };
                            let trace = view.clone();
                            menu.item(item("Export as Markdown…", false))
                                .item(item("Export with attachments (ZIP)…", true))
                                .separator()
                                .item(PopupMenuItem::new("Show trace").on_click(
                                    move |_, window, cx| {
                                        trace.update(cx, |app, cx| {
                                            app.show_trace(index, window, cx);
                                        });
                                    },
                                ))
                        }),
                )
            },
        )
}
