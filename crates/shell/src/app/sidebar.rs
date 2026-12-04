//! The left sidebar, the full height of the window: the workspace's banner, Inbox, Issues and Reviews, then the
//! workspace's threads, and Settings.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::Size;
use gpui_kit::component::{Icon, IconName, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, SharedString, Stateful, div, px};
use vivianne_runtime::store::Summary;
use vivianne_ui_base::focus::Reachable as _;

use super::{AppView, Page, banner, page};
use crate::settings;
use crate::theme::{self, color};

pub const WIDTH: f32 = 248.0;
/// Chats on disk listed under the open ones. Home has the rest.
const RECENT: usize = 40;
/// Open chats listed before "N more".
const OPEN_LISTED: usize = 20;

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
        .text_size(theme::rem(theme::TEXT_SM))
        .text_color(color(if selected { p.ink } else { p.ink_muted }))
        .when(selected, |row| row.bg(color(p.surface_2)))
        .hover(move |style| style.bg(color(p.surface_2)))
        .active(crate::theme::pressed)
        // Tab reaches every row, Enter and Space open it, Up and Down move along the list.
        .reachable_list()
}

fn icon(name: impl Into<Icon>) -> Icon {
    Icon::new(name.into())
        .size(px(15.0))
        .text_color(color(theme::palette().ink_subtle))
}

fn one_line(text: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().child(text.into())
}

/// A quiet line in the list: "12 more", or what to do when it is empty.
fn note(text: impl Into<SharedString>) -> AnyElement {
    div()
        .px(px(8.0))
        .py(px(4.0))
        .text_size(theme::rem(theme::TEXT_XS))
        .text_color(color(theme::palette().ink_subtle))
        .child(text.into())
        .into_any_element()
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

pub fn render(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    let p = theme::palette();
    div()
        .w(px(WIDTH))
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .bg(color(p.sidebar))
        .when(app.sidebar_on_left(), |edge| edge.border_r_1())
        .when(!app.sidebar_on_left(), |edge| edge.border_l_1())
        .border_color(color(p.hairline))
        .child(banner::render(app, cx))
        .child(below(app, cx))
}

fn below(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    let (open, saved) = (open_chats(app, cx), saved_chats(app, cx));
    let empty = open.is_empty() && saved.is_empty();
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .px(px(8.0))
        .pb(px(8.0))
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
                .children(open)
                .children(saved)
                .children(empty.then(|| note("No threads in this project yet. Start one from Home."))),
        )
        .child(foot(app, cx))
}

/// Settings and Usage, as two icons at the foot.
fn foot(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    div()
        .flex()
        .gap(px(2.0))
        .pt(px(4.0))
        .child(
            Button::new("sidebar-settings")
                .ghost()
                .icon(IconName::Settings)
                .tooltip("Settings")
                .on_click(cx.listener(|app, _, window, cx| {
                    settings::open(window, cx, vivianne_ui_chat::memory_settings::port(&app.workspace));
                })),
        )
        .child(
            Button::new("sidebar-usage")
                .ghost()
                .selected(app.page == Page::Usage)
                .icon(Icon::empty().path("icons/chart-column.svg"))
                .tooltip("Usage")
                .on_click(cx.listener(|app, _, window, cx| app.go(Page::Usage, window, cx))),
        )
}

fn pages(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .pt(px(8.0))
        .children(page::listed().map(|listed| {
            let to = listed.page;
            row(listed.id, app.page == to)
                .child(icon(listed.icon))
                .children(to.name())
                .on_click(cx.listener(move |app, _, window, cx| app.go(to, window, cx)))
        }))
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
    let more = vivianne_ui_base::text::more(chats.len(), OPEN_LISTED);
    chats
        .into_iter()
        .take(OPEN_LISTED)
        .map(|(index, title, running)| {
            let selected = app.page == Page::Thread(index);
            let group = SharedString::from(format!("sidebar-chat-{index}"));
            row(format!("sidebar-open-{index}"), selected)
                .group(group.clone())
                .child(one_line(title).flex_1().font_family(crate::assets::ALTERNATE_FAMILY))
                // Working: a spinner where the close button goes.
                .child(if running {
                    vivianne_ui_base::motion::spinner(Size::XSmall, Some(color(theme::palette().accent_text).into()))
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
        .chain(more.map(note))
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
                .child(one_line(crate::chat::saved_title(&chat.title)).flex_1().font_family(crate::assets::ALTERNATE_FAMILY))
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
