//! The Home page: Projects with their threads, and 24/7 agents.

use std::path::PathBuf;

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, Window, div, px};

// What every screen stands on is in `ui-base`; the names stay as they were, so `crate::theme` still reads.
pub(crate) use vivianne_ui_base::{theme};

mod machines;

use vivianne_ui_base::tip::clipped;

use crate::theme::color;

/// What Home asks the app to do.
#[derive(Debug, Clone)]
pub enum HomeEvent {
    NewThread,
    /// Look at another project's threads: switch to it but stay on this page.
    BrowseProject(PathBuf),
    OpenThread(usize),
    /// A thread kept on disk that is not open: its id.
    OpenSaved(String),
    /// Work in another project: its folder.
    SwitchProject(PathBuf),
}

/// One open thread as Home lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadRow {
    pub title: String,
    pub running: bool,
    /// The id of a thread kept on disk that is not open. `None` for an open thread.
    pub saved: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HomeTab {
    Projects,
    Agents,
    Machines,
}

const COLUMN_MAX: f32 = 1040.0;
const PROJECT_LIST_WIDTH: f32 = 240.0;
const GENERAL: &str = "General";
/// Threads listed in a project before "N more"; the search finds the rest.
const THREADS_LISTED: usize = 100;

pub struct HomeView {
    tab: HomeTab,
    /// 0 is General, 1 is the open project folder.
    selected_project: usize,
    project_name: String,
    project_path: PathBuf,
    /// Every project, with its folder.
    projects: Vec<(String, PathBuf)>,
    search: Entity<InputState>,
    threads: Vec<ThreadRow>,
    /// What the saved machines last showed, so the page only repaints when it changed.
    machine_views: Vec<vivianne_remote::client::View>,
    /// Machines folded shut, by id.
    folded: std::collections::HashSet<String>,
    /// The inputs of each machine's block.
    machine_ui: machines::Inputs,
}

impl EventEmitter<HomeEvent> for HomeView {}

impl HomeView {
    pub fn new(project_path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let project_name = project_path.file_name().map_or_else(
            || project_path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search threads"));
        Self {
            tab: HomeTab::Projects,
            selected_project: 1,
            project_name,
            projects: if vivianne_ui_base::worst::enabled() {
                vivianne_ui_base::worst::projects()
            } else {
                vivianne_runtime::projects::list()
                    .into_iter()
                    .filter_map(|p| p.path.map(|path| (p.name, PathBuf::from(path))))
                    .collect()
            },
            project_path,
            search,
            threads: Vec::new(),
            machine_views: Vec::new(),
            folded: std::collections::HashSet::new(),
            machine_ui: machines::Inputs::new(),
        }
        .watching_machines(cx)
    }

    /// The machines connect and drop by themselves, so Home looks at them every second and repaints only on change.
    fn watching_machines(self, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                if !vivianne_ui_base::perf::window_active() {
                    continue;
                }
                let mut views = vivianne_remote::client::Hub::global().views();
                if vivianne_ui_base::worst::enabled() {
                    views = vivianne_ui_base::worst::machines(views);
                }
                let alive = this
                    .update(cx, |home, cx| {
                        // Only the Machines tab shows them.
                        if home.tab != HomeTab::Machines {
                            return;
                        }
                        if home.machine_views != views {
                            home.machine_views = views;
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
        self
    }

    /// Keep the list in step with the open threads; only repaints on change.
    pub fn set_threads(&mut self, threads: Vec<ThreadRow>, cx: &mut Context<Self>) {
        if self.threads != threads {
            self.threads = threads;
            cx.notify();
        }
    }

    fn tab_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = match self.tab {
            HomeTab::Projects => 0,
            HomeTab::Agents => 1,
            HomeTab::Machines => 2,
        };
        TabBar::new("home-tabs")
            .segmented()
            .selected_index(selected)
            .on_click(cx.listener(|home, index: &usize, _window, cx| {
                home.tab = match *index {
                    0 => HomeTab::Projects,
                    1 => HomeTab::Agents,
                    _ => HomeTab::Machines,
                };
                // Machines stream their runs and terminals only while their page is open.
                vivianne_remote::client::Hub::global()
                    .set_all_in_view(home.tab == HomeTab::Machines);
                cx.notify();
            }))
            .child(Tab::new().label("Projects"))
            .child(Tab::new().label("24/7 agents"))
            .child(Tab::new().label("Machines"))
    }

    fn project_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let names: Vec<String> = std::iter::once(GENERAL.to_owned())
            .chain(self.projects.iter().map(|(name, _)| name.clone()))
            .collect();
        div()
            .w(px(PROJECT_LIST_WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(6.0))
                    .child(
                        div()
                            .text_color(color(theme::palette().ink_muted))
                            .child("Projects"),
                    )
                    .child(
                        Button::new("new-project")
                            .ghost()
                            .icon(IconName::Plus)
                            .tooltip("Creating a project from here is not available yet")
                            .disabled(true),
                    ),
            )
            .children(names.into_iter().enumerate().map(|(index, name)| {
                // The project that is open is the selected one; General is picked in place.
                let selected = if index == 0 {
                    self.selected_project == 0
                } else {
                    self.selected_project != 0
                        && self
                            .projects
                            .get(index - 1)
                            .is_some_and(|(_, path)| *path == self.project_path)
                };
                div()
                    .id(("project", index))
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(theme::RADIUS_CONTROL))
                    .cursor_pointer()
                    .text_color(color(if selected {
                        theme::palette().ink
                    } else {
                        theme::palette().ink_muted
                    }))
                    .when(selected, |row| row.bg(color(theme::palette().surface_2)))
                    .hover(|style| {
                        style
                            .bg(color(theme::palette().surface_1))
                            .text_color(color(theme::palette().ink))
                    })
                    .on_click(cx.listener(move |home, _event, _window, cx| {
                        match index.checked_sub(1).and_then(|i| home.projects.get(i)) {
                            Some((_, path)) if *path != home.project_path => {
                                cx.emit(HomeEvent::BrowseProject(path.clone()))
                            }
                            Some(_) => home.selected_project = 1,
                            None => home.selected_project = 0,
                        }
                        cx.notify();
                    }))
                    .child(clipped(format!("project-name-{index}"), name))
            }))
    }

    fn project_detail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (heading, subtitle) = if self.selected_project == 0 {
            (
                GENERAL.to_owned(),
                "Questions not tied to a project".to_owned(),
            )
        } else {
            (
                self.project_name.clone(),
                self.project_path.display().to_string(),
            )
        };
        let query = self.search.read(cx).value().to_lowercase();
        let rows: Vec<(usize, ThreadRow)> = self
            .threads
            .iter()
            .cloned()
            .enumerate()
            .filter(|(_, row)| query.is_empty() || row.title.to_lowercase().contains(&query))
            .collect();
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                clipped("home-project-heading", heading)
                                    .text_size(theme::rem(theme::TEXT_TITLE - 2.0))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD),
                            )
                            .child(
                                clipped("home-project-path", subtitle)
                                    .text_size(theme::rem(12.0))
                                    .text_color(color(theme::palette().ink_muted)),
                            ),
                    )
                    .child(
                        Button::new("home-new-thread")
                            .primary()
                            .label("New thread")
                            .on_click(cx.listener(|_home, _event, _window, cx| {
                                cx.emit(HomeEvent::NewThread);
                            })),
                    ),
            )
            .child(Input::new(&self.search))
            .child(Self::thread_list(rows, !query.is_empty(), cx))
    }

    fn thread_list(
        rows: Vec<(usize, ThreadRow)>,
        searching: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if rows.is_empty() {
            return div()
                .py(px(32.0))
                .flex()
                .justify_center()
                .text_color(color(theme::palette().ink_muted))
                .child(if searching {
                    "No thread matches that search."
                } else {
                    "No threads yet. New thread starts one."
                })
                .into_any_element();
        }
        let more = vivianne_ui_base::text::more(rows.len(), THREADS_LISTED);
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(rows.into_iter().take(THREADS_LISTED).map(|(index, row)| {
                let status = match (&row.saved, row.running) {
                    (Some(_), _) => "Saved",
                    (None, true) => "Working",
                    (None, false) => "Idle",
                };
                let saved = row.saved.clone();
                div()
                    .id(("thread-row", index))
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(40.0))
                    .px(px(12.0))
                    .rounded(px(theme::RADIUS_CONTROL))
                    .cursor_pointer()
                    .hover(|style| style.bg(color(theme::palette().surface_2)))
                    .active(crate::theme::pressed)
                    .on_click(cx.listener(move |_home, _event, _window, cx| {
                        cx.emit(match &saved {
                            Some(id) => HomeEvent::OpenSaved(id.clone()),
                            None => HomeEvent::OpenThread(index),
                        });
                    }))
                    .gap(px(12.0))
                    .child(clipped(format!("thread-title-{index}"), row.title).flex_1())
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::rem(12.0))
                            .text_color(color(theme::palette().ink_muted))
                            .child(status),
                    )
            }))
            .children(more.map(|more| {
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .text_size(theme::rem(12.0))
                    .text_color(color(theme::palette().ink_subtle))
                    .child(more)
            }))
            .into_any_element()
    }

    fn agents() -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_color(color(theme::palette().ink_muted))
                            .child("Agents that keep working on a goal while you are away."),
                    )
                    .child(
                        Button::new("new-agent")
                            .primary()
                            .label("New agent")
                            .disabled(true),
                    ),
            )
            .child(
                div()
                    .py(px(48.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.0))
                    .rounded(px(theme::RADIUS_SURFACE))
                    .border_1()
                    .border_color(color(theme::palette().hairline_strong))
                    .text_color(color(theme::palette().ink_muted))
                    .child(Icon::new(IconName::Bot).size_6())
                    .child("No 24/7 agents yet"),
            )
    }
}

impl Render for HomeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.tab {
            HomeTab::Projects => div()
                .flex()
                .gap(px(24.0))
                .child(self.project_list(cx))
                .child(self.project_detail(cx))
                .into_any_element(),
            HomeTab::Agents => Self::agents().into_any_element(),
            HomeTab::Machines => self.machines(window, cx).into_any_element(),
        };
        div()
            .id("home")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .justify_center()
            .px(px(theme::SIDE_PAD))
            .py(px(24.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(COLUMN_MAX))
                    .flex()
                    .flex_col()
                    .gap(px(20.0))
                    .child(div().flex().child(self.tab_bar(cx)))
                    .child(body),
            )
    }
}
