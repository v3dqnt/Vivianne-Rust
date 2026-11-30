//! The left sidebar: starting and finding work. New chat and Home, the shared projects you belong to and the way
//! to the rest of them, then your chats from every project, each saying which project it is in.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, SharedString, Stateful, div, px};
use vivianne_runtime::store::Summary;

use super::{AppView, Page};
use crate::settings;
use crate::theme::{self, color};

pub const WIDTH: f32 = 248.0;
/// Chats on disk listed under the open ones. Home has the rest of this project's.
const RECENT: usize = 40;

/// A project folder by its last part.
pub fn project_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The saved chats to list: newest first, without those already open.
pub fn recent<'a>(
    saved: &'a [(String, Summary)],
    open: &[String],
) -> impl Iterator<Item = &'a (String, Summary)> {
    saved
        .iter()
        .filter(|(_, chat)| !open.contains(&chat.id))
        .take(RECENT)
}

fn row(id: impl Into<SharedString>, selected: bool) -> Stateful<Div> {
    let p = theme::palette();
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(8.0))
        .py(px(4.0))
        .min_h(px(30.0))
        .rounded(px(theme::RADIUS_CONTROL))
        .cursor_pointer()
        .text_size(px(theme::TEXT_SM))
        .text_color(color(if selected { p.ink } else { p.ink_muted }))
        .when(selected, |row| row.bg(color(p.surface_2)))
        .hover(move |style| style.bg(color(p.surface_2)))
}

fn icon(name: IconName) -> Icon {
    Icon::new(name)
        .size(px(15.0))
        .text_color(color(theme::palette().ink_subtle))
}

fn one_line(text: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().child(text.into())
}

/// A chat: what it is about, and under that the project it is in.
fn two_lines(title: String, project: String) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(one_line(title))
        .child(
            one_line(project)
                .text_size(px(11.0))
                .text_color(color(theme::palette().ink_subtle)),
        )
}

fn heading(text: &str) -> Div {
    theme::label(text).px(px(8.0)).pt(px(14.0)).pb(px(4.0))
}

pub fn render(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    let p = theme::palette();
    div()
        .w(px(WIDTH))
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .px(px(8.0))
        .py(px(8.0))
        .bg(color(p.surface_1))
        .border_r_1()
        .border_color(color(p.hairline))
        .child(top(app, cx))
        .child(
            div()
                .id("sidebar-lists")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(heading("Shared projects"))
                .children(shared(app, cx))
                .child(heading("Chats"))
                .children(open_chats(app, cx))
                .children(saved_chats(app, cx)),
        )
        .child(
            row("sidebar-settings", false)
                .child(icon(IconName::Settings))
                .child("Settings")
                .on_click(cx.listener(|_, _, window, cx| settings::open(window, cx))),
        )
}

fn top(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .child(
            row("sidebar-new", false)
                .child(icon(IconName::Plus))
                .child("New chat")
                .on_click(cx.listener(|app, _, window, cx| app.new_thread(window, cx))),
        )
        .child(
            row("sidebar-home", app.page == Page::Home)
                .child(icon(IconName::LayoutDashboard))
                .child("Home")
                .on_click(cx.listener(|app, _, _, cx| app.show_home(cx))),
        )
}

/// The way into shared projects, then the ones you belong to. Their names are strangers' text: plain, one line.
fn shared(app: &AppView, cx: &mut Context<AppView>) -> Vec<AnyElement> {
    let explore = app.explore.read(cx);
    let (viewing, memberships) = (explore.viewing(), explore.memberships());
    let on_explore = app.page == Page::Explore;
    let browse = row("sidebar-explore", on_explore && viewing.is_none())
        .child(icon(IconName::Globe))
        .child("Explore projects")
        .on_click(cx.listener(|app, _, _, cx| app.show_explore(None, cx)))
        .into_any_element();
    let mine = memberships.into_iter().enumerate().map(|(index, listing)| {
        let selected = on_explore && viewing.as_ref() == Some(&listing.id);
        let name = listing.name.clone();
        row(format!("sidebar-project-{index}"), selected)
            .child(icon(IconName::Folder))
            .child(one_line(name).flex_1())
            .on_click(cx.listener(move |app, _, _, cx| app.show_explore(Some(listing.clone()), cx)))
            .into_any_element()
    });
    std::iter::once(browse).chain(mine).collect()
}

fn open_chats(app: &AppView, cx: &mut Context<AppView>) -> Vec<AnyElement> {
    let chats: Vec<(String, String, bool)> = app
        .threads
        .iter()
        .map(|thread| {
            let chat = thread.chat.read(cx);
            (
                chat.title(),
                project_name(chat.workspace()),
                chat.is_running(),
            )
        })
        .collect();
    chats
        .into_iter()
        .enumerate()
        .map(|(index, (title, project, running))| {
            let selected = app.page == Page::Thread(index);
            let group = SharedString::from(format!("sidebar-chat-{index}"));
            row(format!("sidebar-open-{index}"), selected)
                .group(group.clone())
                .child(two_lines(title, project))
                // Working: a spinner where the close button goes.
                .child(if running {
                    Spinner::new()
                        .xsmall()
                        .color(color(theme::palette().accent_text).into())
                        .into_any_element()
                } else {
                    div()
                        .when(!selected, |slot| {
                            slot.invisible().group_hover(group, |style| style.visible())
                        })
                        .child(
                            Button::new(("sidebar-close", index))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .tooltip("Close this chat")
                                .on_click(cx.listener(move |app, _, window, cx| {
                                    cx.stop_propagation();
                                    app.close_thread(index, window, cx);
                                })),
                        )
                        .into_any_element()
                })
                .on_click(
                    cx.listener(move |app, _, window, cx| app.go_to_thread(index, window, cx)),
                )
                .into_any_element()
        })
        .collect()
}

fn saved_chats(app: &AppView, cx: &mut Context<AppView>) -> Vec<AnyElement> {
    let open: Vec<String> = app
        .threads
        .iter()
        .filter_map(|t| t.chat.read(cx).thread_id().map(str::to_owned))
        .collect();
    recent(&app.recent, &open)
        .enumerate()
        .map(|(index, (workspace, chat))| {
            let (folder, id) = (PathBuf::from(workspace), chat.id.clone());
            row(format!("sidebar-saved-{index}"), false)
                .child(two_lines(chat.title.clone(), project_name(&folder)))
                .on_click(cx.listener(move |app, _, window, cx| {
                    app.open_recent(folder.clone(), &id, window, cx);
                }))
                .into_any_element()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(workspace: &str, id: &str) -> (String, Summary) {
        (
            workspace.to_owned(),
            Summary {
                id: id.to_owned(),
                title: id.to_owned(),
                updated_at: 0,
            },
        )
    }

    #[test]
    fn open_chats_are_not_listed_twice_and_each_names_its_project() {
        let all = [saved("/w/alpha", "a"), saved("/w/beta", "b")];
        let listed: Vec<_> = recent(&all, &["a".to_owned()])
            .map(|(folder, chat)| (project_name(Path::new(folder)), chat.id.as_str()))
            .collect();
        assert_eq!(listed, [("beta".to_owned(), "b")]);
        assert_eq!(project_name(Path::new("/")), "/");
    }

    #[test]
    fn only_so_many_saved_chats_are_listed() {
        let all: Vec<_> = (0..100).map(|n| saved("/w", &n.to_string())).collect();
        assert_eq!(recent(&all, &[]).count(), RECENT);
    }
}
