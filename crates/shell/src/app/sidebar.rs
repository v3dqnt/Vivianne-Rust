//! The left sidebar, the full height of the window: the collapse button, the workspace's name with its menu,
//! Inbox, Issues and Reviews, then the workspace's threads, and Settings.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, MouseButton, SharedString, Stateful, WindowControlArea, div, px,
};
use vivianne_runtime::store::Summary;

use super::{AppView, Page, switcher};
use crate::settings;
use crate::theme::{self, color};

pub const WIDTH: f32 = 248.0;
/// Chats on disk listed under the open ones. Home has the rest.
const RECENT: usize = 40;
/// The room macOS's window buttons take at the top left.
const MAC_BUTTONS: f32 = if cfg!(target_os = "macos") { 72.0 } else { 0.0 };

/// A project folder by its last part.
pub fn project_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The saved chats of `workspace` to list: newest first, without those already open.
pub fn recent<'a>(
    saved: &'a [(String, Summary)],
    workspace: &'a Path,
    open: &'a [String],
) -> impl Iterator<Item = &'a (String, Summary)> {
    saved
        .iter()
        .filter(move |(folder, chat)| Path::new(folder) == workspace && !open.contains(&chat.id))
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

fn icon(name: impl Into<Icon>) -> Icon {
    Icon::new(name.into())
        .size(px(15.0))
        .text_color(color(theme::palette().ink_subtle))
}

fn one_line(text: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().child(text.into())
}

fn heading(text: &str) -> Div {
    theme::label(text).px(px(8.0)).pt(px(14.0)).pb(px(4.0))
}

/// Hides or shows the sidebar. The strip over the page has it while the sidebar is hidden.
pub fn collapse_button(cx: &mut Context<AppView>) -> Button {
    Button::new("toggle-sidebar")
        .ghost()
        .small()
        .icon(IconName::PanelLeft)
        .tooltip("Show or hide the sidebar")
        .on_click(cx.listener(|app, _, _, cx| app.toggle_sidebar(cx)))
}

/// The top of the sidebar, which also drags the window: there is no header bar above it.
fn top(cx: &mut Context<AppView>) -> impl IntoElement {
    div()
        .h(px(34.0))
        .flex_none()
        .flex()
        .items_center()
        .pl(px(MAC_BUTTONS))
        .child(collapse_button(cx))
        .child(
            div()
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()),
        )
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
        .pb(px(8.0))
        .bg(color(p.sidebar))
        .border_r_1()
        .border_color(color(p.hairline))
        .child(top(cx))
        .child(switcher::render(app, cx))
        .child(pages(app, cx))
        .child(
            div()
                .id("sidebar-threads")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(heading("Threads"))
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

fn pages(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .pt(px(8.0))
        .child(
            row("sidebar-inbox", app.page == Page::Inbox)
                .child(icon(IconName::Inbox))
                .child("Inbox")
                .on_click(cx.listener(|app, _, _, cx| app.show_inbox(cx))),
        )
        .child(
            row("sidebar-issues", app.page == Page::Issues)
                .child(icon(Icon::empty().path("icons/circle-dot.svg")))
                .child("Issues")
                .on_click(cx.listener(|app, _, window, cx| app.show_issues(window, cx))),
        )
        .child(
            row("sidebar-reviews", app.page == Page::Reviews)
                .child(icon(Icon::empty().path("icons/git-pull-request.svg")))
                .child("Reviews")
                .on_click(cx.listener(|app, _, window, cx| app.show_reviews(window, cx))),
        )
}

fn open_chats(app: &AppView, cx: &mut Context<AppView>) -> Vec<AnyElement> {
    // The index is the chat's among all open ones, whichever workspace they are in.
    let chats: Vec<(usize, String, bool)> = app
        .threads
        .iter()
        .enumerate()
        .filter_map(|(index, thread)| {
            let chat = thread.chat.read(cx);
            (chat.workspace() == app.workspace.as_path())
                .then(|| (index, chat.title(), chat.is_running()))
        })
        .collect();
    chats
        .into_iter()
        .map(|(index, title, running)| {
            let selected = app.page == Page::Thread(index);
            let group = SharedString::from(format!("sidebar-chat-{index}"));
            row(format!("sidebar-open-{index}"), selected)
                .group(group.clone())
                .child(one_line(title).flex_1())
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
    recent(&app.recent, &app.workspace, &open)
        .enumerate()
        .map(|(index, (workspace, chat))| {
            let (folder, id) = (PathBuf::from(workspace), chat.id.clone());
            row(format!("sidebar-saved-{index}"), false)
                .child(one_line(chat.title.clone()).flex_1())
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
    fn only_this_workspaces_chats_are_listed_and_open_ones_not_twice() {
        let all = [
            saved("/w/alpha", "a"),
            saved("/w/beta", "b"),
            saved("/w/beta", "c"),
        ];
        let open = ["b".to_owned()];
        let listed: Vec<_> = recent(&all, Path::new("/w/beta"), &open)
            .map(|(_, chat)| chat.id.as_str())
            .collect();
        assert_eq!(listed, ["c"]);
        assert_eq!(project_name(Path::new("/w/beta")), "beta");
        assert_eq!(project_name(Path::new("/")), "/");
    }

    #[test]
    fn only_so_many_saved_chats_are_listed() {
        let all: Vec<_> = (0..100).map(|n| saved("/w", &n.to_string())).collect();
        assert_eq!(recent(&all, Path::new("/w"), &[]).count(), RECENT);
    }
}
