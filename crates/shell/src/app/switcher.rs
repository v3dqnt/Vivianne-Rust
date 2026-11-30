//! The workspace's name at the top of the sidebar, with its menu (your other folders and shared projects), search
//! and new chat. A shared project's name is a stranger's text: it is shown as plain text.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, div, px};

use super::AppView;
use super::sidebar::project_name;
use crate::theme::{self, color};

/// Two letters to stand for a name: the first of its first two words, or its first two.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let letters: String = match words.as_slice() {
        [] => "?".to_owned(),
        [one] => one.chars().take(2).collect(),
        [first, second, ..] => first
            .chars()
            .take(1)
            .chain(second.chars().take(1))
            .collect(),
    };
    letters.to_uppercase()
}

fn avatar(name: &str) -> impl IntoElement {
    let p = theme::palette();
    div()
        .size(px(20.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme::RADIUS_TAB))
        .bg(color(p.accent))
        .text_color(color(p.on_accent))
        .text_size(px(10.0))
        .font_weight(FontWeight::BOLD)
        .child(initials(name))
}

pub fn render(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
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
    div()
        .flex()
        .items_center()
        .gap(px(2.0))
        .child(
            div().flex_1().min_w_0().flex().child(
                Button::new("workspace")
                    .ghost()
                    .small()
                    .child(avatar(&name))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.clone()),
                    )
                    .child(
                        Icon::new(IconName::ChevronDown)
                            .size(px(14.0))
                            .text_color(color(theme::palette().ink_subtle)),
                    )
                    .dropdown_menu(move |mut menu, _window, _cx| {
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
                        let view = view.clone();
                        menu.separator()
                            .item(PopupMenuItem::new("Explore projects").on_click(
                                move |_, _, cx| {
                                    view.update(cx, |app, cx| app.show_explore(None, cx));
                                },
                            ))
                    }),
            ),
        )
        .child(
            Button::new("workspace-search")
                .ghost()
                .small()
                .icon(IconName::Search)
                .tooltip("Search this workspace's threads")
                .on_click(cx.listener(|app, _, _, cx| app.show_home(cx))),
        )
        .child(
            Button::new("workspace-new-chat")
                .ghost()
                .small()
                .icon(Icon::empty().path("icons/square-pen.svg"))
                .tooltip("New chat")
                .on_click(cx.listener(|app, _, window, cx| app.new_thread(window, cx))),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_stood_for_by_two_letters() {
        for (name, letters) in [
            ("Vivianne.rs", "VR"),
            ("vivianne", "VI"),
            ("chart maker", "CM"),
            ("x", "X"),
            ("//", "?"),
        ] {
            assert_eq!(initials(name), letters, "{name}");
        }
    }
}
