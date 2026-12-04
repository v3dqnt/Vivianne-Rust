//! The workspace's name at the top of the sidebar, with its menu (your other folders and shared projects), search
//! and new chat. A shared project's name is a stranger's text: it is shown as plain text.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, Window, div, px};

use super::{AppView, banner};
use super::sidebar::project_name;
use crate::theme;

pub fn render(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    let variant = banner::on_banner(cx);
    let name = project_name(&app.workspace);
    let view = cx.entity();
    // A chat working in another workspace is marked here, since its row is not in the list.
    let working: Vec<PathBuf> = app
        .threads
        .iter()
        .filter_map(|thread| {
            let chat = thread.chat.read(cx);
            chat.is_running().then(|| chat.workspace().to_path_buf())
        })
        .collect();
    let folders: Vec<(PathBuf, String)> = app
        .folders
        .iter()
        .map(|folder| {
            let mut label = project_name(folder);
            if working.contains(folder) {
                label.push_str(" · working");
            }
            (folder.clone(), label)
        })
        .collect();
    let shared = app.explore.read(cx).memberships();
    let current = app.workspace.clone();
    let has_banner = app.banner.is_some();
    let menu = move |mut menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
        for (folder, label) in &folders {
            let (view, folder) = (view.clone(), folder.clone());
            let item = PopupMenuItem::new(label.clone())
                .checked(folder == current)
                .on_click(move |_, window, cx| {
                    let folder = folder.clone();
                    view.update(cx, |app, cx| {
                        app.show_workspace(folder, window, cx);
                    });
                });
            menu = menu.item(item);
        }
        if !shared.is_empty() {
            menu = menu.separator();
        }
        for listing in &shared {
            let (view, listing) = (view.clone(), listing.clone());
            menu = menu.item(PopupMenuItem::new(listing.name.clone()).on_click(
                move |_, _, cx| {
                    let listing = listing.clone();
                    view.update(cx, |app, cx| {
                        app.show_explore(Some(listing), cx);
                    });
                },
            ));
        }
        let (choose, remove) = (view.clone(), view.clone());
        menu = menu.separator().item(
            PopupMenuItem::new("Choose banner picture…").on_click(
                move |_, window, cx| {
                    choose.update(cx, |app, cx| app.choose_banner(window, cx));
                },
            ),
        );
        if has_banner {
            menu = menu.item(PopupMenuItem::new("Remove banner picture").on_click(
                move |_, _, cx| {
                    remove.update(cx, |app, cx| {
                        let workspace = app.workspace.clone();
                        app.keep_banner(&workspace, None, cx);
                    });
                },
            ));
        }
        let view = view.clone();
        menu.separator()
            .item(PopupMenuItem::new("Explore projects").on_click(
                move |_, _, cx| {
                    view.update(cx, |app, cx| app.show_explore(None, cx));
                },
            ))
    };
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(name_cell(name, variant, menu))
        .child(
            Button::new("workspace-search")
                .custom(variant)
                .small()
                .icon(IconName::Search)
                .tooltip("Search this workspace's threads")
                .on_click(cx.listener(|app, _, _, cx| app.show_home(cx))),
        )
        .child(
            Button::new("workspace-new-chat")
                .custom(variant)
                .small()
                .icon(Icon::empty().path("icons/square-pen.svg"))
                .tooltip("New chat")
                .on_click(cx.listener(|app, _, window, cx| app.new_thread(window, cx))),
        )
}

/// The name, with the menu it opens. It takes what room the buttons beside it leave and is cut
/// short past that.
fn name_cell(
    name: String,
    variant: ButtonCustomVariant,
    menu: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
) -> Div {
    // The menu puts a box of its own around the button, which a row would size to the whole name.
    // A column holds that box to the cell's width, and the button fills it.
    div().flex_1().min_w_0().flex().flex_col().child(
        Button::new("workspace")
            .custom(variant)
            .small()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .debug_selector(|| "workspace-name".to_owned())
                            .min_w_0()
                            .truncate()
                            .text_size(theme::rem(theme::TEXT_BASE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(
                        Icon::new(IconName::ChevronDown)
                            .flex_none()
                            .size(px(14.0))
                            .text_color(banner::chevron()),
                    ),
            )
            .dropdown_menu(menu),
    )
}

#[cfg(test)]
#[path = "switcher_tests.rs"]
mod tests;
