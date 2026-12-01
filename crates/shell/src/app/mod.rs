//! The app window: the sidebar, full height, beside a strip and then Home, a chat with its rail, or another page.

mod banner;
mod below;
mod pages;
pub mod requests;
mod session_actions;
mod sidebar;
mod switcher;
mod titlebar;
mod workspace;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable, Subscription, Window, div, px};
use tokio::runtime::Runtime;
use vivianne_providers::env::Selection;

use crate::agent_setup;
use crate::chat::{ChatEvent, ChatHost, ChatView};
use crate::git::{GitEvent, GitView, Issues, Prs};
use crate::home::{HomeEvent, HomeView, ThreadRow};
use crate::pair::{PairEvent, PairView};
use crate::rail::TraceView;
use crate::rail::dock::{Dock, DockEvent};
use crate::rail::history::{ChangesEvent, ChangesPage};
use crate::rail::terminal::TerminalView;
use crate::theme::{self, color};
use crate::{ToggleSidebar, ToggleTerminal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    /// Messages for the workspace.
    Inbox,
    /// The repository's issues.
    Issues,
    /// The repository's pull requests.
    Reviews,
    /// The folder's files.
    Files,
    /// The trace of a chat, by its index in `AppView::threads`.
    Trace(usize),
    /// The project's repository.
    Git,
    /// Working on the project with a partner.
    Pair,
    /// Shared projects on the service.
    Explore,
    /// Index into `AppView::threads`.
    Thread(usize),
}

struct Thread {
    chat: Entity<ChatView>,
}

/// The views that belong to one project: its Home, its changes and its repository.
struct Views {
    home: Entity<HomeView>,
    changes: Entity<ChangesPage>,
    /// Keeps what changes in the folder, while it is the one open.
    _watching: Option<vivianne_runtime::edits::Watching>,
    /// How the folder's dev server starts, when it has one.
    dev_command: Option<String>,
    git: Entity<GitView>,
    pair: Entity<PairView>,
    /// Made when first opened.
    issues: Option<(Entity<Issues>, Subscription)>,
    reviews: Option<(Entity<Prs>, Subscription)>,
    _events: [Subscription; 4],
}

pub struct AppView {
    runtime: Arc<Runtime>,
    /// The project new threads start in.
    workspace: PathBuf,
    threads: Vec<Thread>,
    page: Page,
    views: Views,
    /// Not part of `views`: shared projects are the same whichever folder is open.
    explore: Entity<crate::explore::ExploreView>,
    sidebar_open: bool,
    /// Above the open chat's message box.
    dock: Entity<Dock>,
    /// Made while a chat's trace is shown.
    trace: Option<Entity<TraceView>>,
    /// One shell per folder, kept until the app closes.
    terminals: HashMap<PathBuf, Entity<TerminalView>>,
    terminal_open: bool,
    /// Chats kept on disk from every project, newest first, for the sidebar.
    recent: Vec<(String, vivianne_runtime::store::Summary)>,
    /// The picture chosen for this workspace's sidebar banner.
    banner: Option<PathBuf>,
    /// The folders you have worked in, for the workspace menu.
    folders: Vec<PathBuf>,
    /// Threads kept on disk for this project, read when Home is shown.
    saved: Vec<vivianne_runtime::store::Summary>,
}

impl AppView {
    pub fn new(
        runtime: Arc<Runtime>,
        workspace: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // The folder the app was started in is a project from now on.
        let _ = vivianne_runtime::projects::add_folder(&workspace);
        let views = Self::views(&workspace, window, cx);
        let dock = cx.new(|_| Dock::default());
        cx.subscribe(&dock, |app, _dock, event, cx| match event {
            DockEvent::UndoLastRun => app.undo_last_run(cx),
        })
        .detach();
        let mut app = Self {
            runtime,
            workspace,
            threads: Vec::new(),
            page: Page::Home,
            views,
            explore: cx.new(|cx| crate::explore::ExploreView::new(window, cx)),
            sidebar_open: true,
            dock,
            trace: None,
            terminals: HashMap::new(),
            terminal_open: false,
            recent: Vec::new(),
            banner: None,
            folders: Vec::new(),
            saved: Vec::new(),
        };
        // The sidebar shows the projects you belong to, so it redraws as they arrive. Nothing is asked of the
        // service unless you have signed in before.
        cx.observe(&app.explore, |_app, _explore, cx| cx.notify())
            .detach();
        app.explore
            .update(cx, crate::explore::ExploreView::connect_if_signed_in);
        app.refresh_recent(cx);
        app.reload_saved();
        crate::backend::start_memory(vec![app.workspace.display().to_string()]);
        app.new_thread(window, cx);
        Self::start_scheduler(window, cx);
        Self::start_requests(window, cx);
        app.offer_resumable(window, cx);
        app
    }

    fn views(workspace: &Path, window: &mut Window, cx: &mut Context<Self>) -> Views {
        let home = cx.new(|cx| HomeView::new(workspace.to_path_buf(), window, cx));
        let changes = cx.new(|cx| ChangesPage::new(workspace.to_path_buf(), cx));
        let changes_events =
            cx.subscribe_in(
                &changes,
                window,
                |app, _page, event, window, cx| match event {
                    ChangesEvent::OpenChat(id) => app.open_saved(id, window, cx),
                },
            );
        let watching = vivianne_runtime::edits::Recording::for_folder(workspace)
            .watch()
            .map_err(|why| vivianne_core::debuglog::log("edits", why))
            .ok();
        let dev_command = vivianne_tools::dev_server::detect_command(workspace);
        let git = cx.new(|cx| GitView::new(workspace.to_path_buf(), cx));
        let pair = cx.new(|cx| PairView::new(workspace.to_path_buf(), window, cx));
        let pair_events =
            cx.subscribe_in(&pair, window, |app, _pair, event, window, cx| match event {
                PairEvent::Back => app.leave_pair(window, cx),
            });
        let home_events =
            cx.subscribe_in(&home, window, |app, _home, event, window, cx| match event {
                HomeEvent::NewThread => app.new_thread(window, cx),
                HomeEvent::OpenThread(index) => app.open_thread(*index, window, cx),
                HomeEvent::OpenSaved(id) => app.open_saved(id, window, cx),
                HomeEvent::SwitchProject(folder) => app.switch_project(folder.clone(), window, cx),
                HomeEvent::BrowseProject(folder) => app.browse_project(folder.clone(), window, cx),
            });
        let git_events =
            cx.subscribe_in(&git, window, |app, _git, event, window, cx| match event {
                GitEvent::Back => app.leave_git(window, cx),
                GitEvent::AskAgent(text) => app.ask_agent(text.clone(), window, cx),
            });
        Views {
            home,
            changes,
            _watching: watching,
            dev_command,
            git,
            pair,
            issues: None,
            reviews: None,
            _events: [home_events, git_events, pair_events, changes_events],
        }
    }

    /// Works in another project: its Home, panel and repository replace the old ones, and a thread starts in it.
    /// Threads open in the old project stay open, each in its own folder.
    /// Changes the project without starting a thread in it: the page stays, now showing that project's threads.
    fn browse_project(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if folder == self.workspace {
            return;
        }
        self.workspace = folder;
        self.views = Self::views(&self.workspace, window, cx);
        self.reload_saved();
        crate::backend::start_memory(vec![self.workspace.display().to_string()]);
        cx.notify();
    }

    fn switch_project(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if folder == self.workspace {
            return;
        }
        // The thread the choice was made in makes way for the new one, if nothing was said in it.
        if let Page::Thread(index) = self.page
            && self
                .threads
                .get(index)
                .is_some_and(|t| t.chat.read(cx).is_empty())
        {
            self.threads.remove(index);
        }
        self.workspace = folder;
        self.views = Self::views(&self.workspace, window, cx);
        self.reload_saved();
        crate::backend::start_memory(vec![self.workspace.display().to_string()]);
        self.new_thread(window, cx);
    }

    fn new_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.add_thread(window, cx);
        self.open_thread(index, window, cx);
    }

    /// Starts a thread in the project without going to it. Its index.
    fn add_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) -> usize {
        let (session, selection) = match agent_setup::new_session(&self.runtime, &self.workspace) {
            Ok((session, selection)) => (Ok(session), selection),
            Err(problem) => (
                Err(problem),
                Selection {
                    provider: String::new(),
                    model: "not configured".to_owned(),
                },
            ),
        };
        let project = self.workspace.file_name().map_or_else(
            || self.workspace.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let host = ChatHost {
            runtime: self.runtime.clone(),
            workspace: self.workspace.clone(),
        };
        let chat = cx.new(|cx| ChatView::new(session, selection, project, host, window, cx));
        // Redraw the tab title and status whenever the chat changes.
        cx.observe(&chat, |_app, _chat, cx| cx.notify()).detach();
        cx.subscribe_in(&chat, window, |app, _chat, event, window, cx| match event {
            ChatEvent::SwitchProject(folder) => app.switch_project(folder.clone(), window, cx),
            ChatEvent::Export => app.export_thread(false, window, cx),
            ChatEvent::NewThread => app.new_thread(window, cx),
            ChatEvent::OpenGit => app.toggle_git(window, cx),
        })
        .detach();
        chat.update(cx, ChatView::refresh_branch);
        let dock = self.dock.clone();
        chat.update(cx, |chat, cx| chat.set_above_composer(dock.into(), cx));
        vivianne_telemetry::track("thread.new", serde_json::json!({}));
        self.threads.push(Thread { chat });
        self.threads.len() - 1
    }

    /// Tasks that were running or waiting when the app last closed, in this project: each is opened in the thread it
    /// was in, with the message that resumes it ready to send. Nothing runs until the person sends it.
    fn offer_resumable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = self.workspace.display().to_string();
        for task in vivianne_runtime::ledger::resumable(&workspace, |id| {
            vivianne_runtime::store::load(id).is_some()
        }) {
            let Some(saved) = vivianne_runtime::store::load(&task.key) else {
                continue;
            };
            // Offered once: whether or not it is taken up, it is not a cut-off run on the next launch too.
            vivianne_runtime::ledger::finish(
                &task.key,
                vivianne_runtime::ledger::Outcome::Paused(
                    "interrupted when the app closed".to_owned(),
                ),
            );
            let index = self.add_thread(window, cx);
            self.threads[index].chat.update(cx, |chat, cx| {
                chat.restore(saved, cx);
                chat.offer_resume(window, cx);
            });
        }
    }

    /// An automation fired: it runs in a thread of its own, started in the background so what the person is
    /// looking at stays.
    fn run_automation(
        &mut self,
        fired: vivianne_runtime::automation::Fired,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let automation = fired.automation;
        let prompt = match &fired.file {
            Some(file) => format!(
                "{}\n\nThe file that set this off: {file}",
                automation.prompt
            ),
            None => automation.prompt.clone(),
        };
        let index = self.add_thread(window, cx);
        vivianne_telemetry::track("automation.fired", serde_json::json!({}));
        self.threads[index].chat.update(cx, |chat, cx| {
            chat.run_automation(&automation.name, &prompt, automation.steps, window, cx)
        });
        cx.notify();
    }

    /// Looks every half minute for automations that are due and runs them.
    fn start_scheduler(window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let due = crate::backend::spawn(async {
                    vivianne_runtime::automation::due(vivianne_runtime::automation::now_ms())
                });
                if let Some(due) = due
                    && let Ok(due) = due.await
                    && !due.is_empty()
                    && this
                        .update_in(cx, |app, window, cx| {
                            for fired in due {
                                app.run_automation(fired, window, cx);
                            }
                        })
                        .is_err()
                {
                    return;
                }
                let scheduled = crate::backend::spawn(async {
                    let now =
                        i64::try_from(vivianne_runtime::automation::now_ms()).unwrap_or(i64::MAX);
                    vivianne_runtime::schedule::store::Store::standard().due(now)
                });
                if let Some(scheduled) = scheduled
                    && let Ok(Ok(scheduled)) = scheduled.await
                    && !scheduled.is_empty()
                    && this
                        .update_in(cx, |app, window, cx| {
                            for due in scheduled {
                                app.run_scheduled(due, window, cx);
                            }
                        })
                        .is_err()
                {
                    return;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(30))
                    .await;
            }
        })
        .detach();
    }

    /// Opens a thread kept on disk, or goes to it if it is already open.
    fn open_saved(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self
            .threads
            .iter()
            .position(|t| t.chat.read(cx).thread_id() == Some(id))
        {
            self.open_thread(index, window, cx);
            return;
        }
        // Reading and parsing a long thread from disk is the slow part of opening it; it runs off the UI thread so
        // the window keeps drawing frames (R2.1) and the thread appears when it is ready.
        let id = id.to_owned();
        let loaded = crate::backend::spawn(async move { vivianne_runtime::store::load(&id) });
        cx.spawn_in(window, async move |this, cx| {
            let saved = match loaded {
                Some(rx) => rx.await.ok().flatten(),
                None => None,
            };
            this.update_in(cx, |app, window, cx| {
                let Some(saved) = saved else {
                    app.reload_saved();
                    cx.notify();
                    return;
                };
                app.new_thread(window, cx);
                if let Some(thread) = app.threads.last() {
                    thread.chat.update(cx, |chat, cx| chat.restore(saved, cx));
                }
            })
            .ok();
        })
        .detach();
    }

    /// The open thread's newest run is undone.
    fn undo_last_run(&mut self, cx: &mut Context<Self>) {
        if let Page::Thread(index) = self.page
            && let Some(thread) = self.threads.get(index)
        {
            thread.chat.update(cx, ChatView::undo_last_run);
        }
    }

    fn reload_saved(&mut self) {
        self.saved = vivianne_runtime::store::list(&self.workspace.display().to_string());
        self.banner = banner::saved(&self.workspace);
    }

    fn open_thread(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(thread) = self.threads.get(index) else {
            return;
        };
        self.page = Page::Thread(index);
        window.focus(&thread.chat.focus_handle(cx), cx);
        cx.notify();
    }

    fn close_thread(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.threads.len() {
            return;
        }
        self.threads.remove(index);
        self.refresh_recent(cx);
        self.page = match self.page {
            _ if self.threads.is_empty() => Page::Home,
            Page::Thread(open) if open == index => Page::Thread(index.min(self.threads.len() - 1)),
            Page::Thread(open) if open > index => Page::Thread(open - 1),
            other => other,
        };
        if let Page::Thread(open) = self.page {
            window.focus(&self.threads[open].chat.focus_handle(cx), cx);
        }
        cx.notify();
    }

    /// Hands the open thread a job and shows it; a thread is started if there is none.
    fn ask_agent(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.threads.is_empty() {
            self.new_thread(window, cx);
        }
        let index = match self.page {
            Page::Thread(index) if index < self.threads.len() => index,
            _ => self.threads.len() - 1,
        };
        self.open_thread(index, window, cx);
        self.threads[index]
            .chat
            .update(cx, |chat, cx| chat.ask(&text, window, cx));
    }

    fn thread_rows(&self, cx: &Context<Self>) -> Vec<ThreadRow> {
        let mut rows: Vec<ThreadRow> = self
            .threads
            .iter()
            .map(|thread| {
                let chat = thread.chat.read(cx);
                ThreadRow {
                    title: chat.title(),
                    running: chat.is_running(),
                    saved: None,
                }
            })
            .collect();
        let open: Vec<Option<&str>> = self
            .threads
            .iter()
            .map(|t| t.chat.read(cx).thread_id())
            .collect();
        rows.extend(
            self.saved
                .iter()
                .filter(|s| !open.contains(&Some(s.id.as_str())))
                .map(|s| ThreadRow {
                    title: s.title.clone(),
                    running: false,
                    saved: Some(s.id.clone()),
                }),
        );
        rows
    }

    fn body(&self) -> gpui_kit::AnyElement {
        match self.page {
            Page::Home => div()
                .flex_1()
                .min_h_0()
                .bg(color(theme::palette().canvas))
                .child(self.views.home.clone())
                .into_any_element(),
            Page::Inbox => div()
                .flex_1()
                .min_h_0()
                .child(workspace::inbox())
                .into_any_element(),
            Page::Issues => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.views.issues.as_ref().map(|(view, _)| view.clone()))
                .into_any_element(),
            Page::Reviews => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.views.reviews.as_ref().map(|(view, _)| view.clone()))
                .into_any_element(),
            Page::Files => div()
                .flex_1()
                .min_h_0()
                .child(self.views.changes.clone())
                .into_any_element(),
            Page::Trace(_) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.trace.clone())
                .into_any_element(),
            Page::Pair => div()
                .flex_1()
                .min_h_0()
                .bg(color(theme::palette().canvas))
                .child(self.views.pair.clone())
                .into_any_element(),
            Page::Git => div()
                .flex_1()
                .min_h_0()
                .bg(color(theme::palette().canvas))
                .child(self.views.git.clone())
                .into_any_element(),
            Page::Explore => div()
                .flex_1()
                .min_h_0()
                .bg(color(theme::palette().canvas))
                .child(self.explore.clone())
                .into_any_element(),
            Page::Thread(index) => div()
                .flex_1()
                .min_h_0()
                .children(self.threads.get(index).map(|thread| thread.chat.clone()))
                .into_any_element(),
        }
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::perf::record_frame();
        if crate::perf::continuous() {
            window.request_animation_frame();
        }
        let rows = self.thread_rows(cx);
        self.views
            .home
            .update(cx, |home, cx| home.set_threads(rows, cx));
        self.follow_chat(cx);
        let terminal = below::terminal(self, cx);
        let sidebar = self
            .sidebar_open
            .then(|| sidebar::render(self, cx).into_any_element());
        div()
            .size_full()
            .flex()
            .text_color(color(theme::palette().ink))
            .text_size(px(14.0))
            .on_action(cx.listener(|app, _: &ToggleSidebar, _, cx| app.toggle_sidebar(cx)))
            .on_action(cx.listener(|app, _: &ToggleTerminal, window, cx| {
                app.toggle_terminal(window, cx);
            }))
            .children(sidebar)
            // The pages size themselves to the space left, so they sit in a column of their own, under the strip.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(color(theme::palette().canvas))
                    .child(titlebar::render(self, cx))
                    .child(self.body())
                    .children(terminal),
            )
    }
}
