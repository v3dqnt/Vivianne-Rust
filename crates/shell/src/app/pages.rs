//! Moving about the window: which page shows, which chat is open, and what is hidden.

use std::path::PathBuf;

use gpui_kit::{Context, Window};

use super::{AppView, Page};
use crate::pair::PairView;

impl AppView {
    /// The Git tab: show the repository, or go back to the last thread.
    pub(super) fn toggle_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page == Page::Git {
            self.leave_git(window, cx);
        } else {
            self.page = Page::Git;
            cx.notify();
        }
    }

    /// The Pair page.
    pub(super) fn open_pair(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Pair;
        self.views.pair.update(cx, PairView::reload);
        cx.notify();
    }

    pub(super) fn leave_pair(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_git(window, cx);
    }

    pub(super) fn leave_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.threads.len() {
            0 => {
                self.page = Page::Home;
                cx.notify();
            }
            count => self.open_thread(count - 1, window, cx),
        }
    }

    /// Reads every project's chats and your folders again, off the UI thread (R2.1).
    pub(super) fn refresh_recent(&mut self, cx: &mut Context<Self>) {
        let Some(found) = crate::backend::spawn(async {
            let folders: Vec<PathBuf> = vivianne_runtime::projects::list()
                .into_iter()
                .filter_map(|project| project.path.map(PathBuf::from))
                .filter(|folder| folder.is_dir())
                .collect();
            (vivianne_runtime::store::list_everywhere(), folders)
        }) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            if let Ok((chats, folders)) = found.await {
                this.update(cx, |app, cx| {
                    app.recent = if vivianne_ui_base::worst::enabled() {
                        vivianne_ui_base::worst::saved_threads(&app.workspace.display().to_string())
                    } else {
                        chats
                    };
                    app.folders = folders;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Goes to an open chat, and to its project if that is another one, so the panel beside it matches.
    pub(super) fn go_to_thread(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(thread) = self.threads.get(index) else {
            return;
        };
        let folder = thread.chat.read(cx).workspace().to_path_buf();
        self.browse_project(folder, window, cx);
        self.open_thread(index, window, cx);
    }

    /// Opens a chat from the sidebar, in the project it belongs to.
    pub(super) fn open_recent(
        &mut self,
        folder: PathBuf,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.browse_project(folder, window, cx);
        self.open_saved(id, window, cx);
    }

    pub(super) fn show_home(&mut self, cx: &mut Context<Self>) {
        self.reload_saved();
        self.refresh_recent(cx);
        self.page = Page::Home;
        cx.notify();
    }

    /// The shared projects page: one project when given, otherwise the directory.
    pub(super) fn show_explore(
        &mut self,
        listing: Option<vivianne_projects::wire::Listing>,
        cx: &mut Context<Self>,
    ) {
        self.page = Page::Explore;
        self.explore
            .update(cx, |explore, cx| explore.go_to(listing, cx));
        cx.notify();
    }

    /// What the agents and models have used, read afresh each time it is opened.
    pub(super) fn show_usage(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Usage;
        self.views.usage.update(cx, crate::usage::UsagePage::load);
        cx.notify();
    }

    pub(super) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }
}
