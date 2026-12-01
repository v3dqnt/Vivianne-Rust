//! What the side panel used to follow and hold: the open chat's work above its message box, the terminal under the
//! page, the Files and Trace pages, and the dev server.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Focusable as _, Window, div, px};

use super::{AppView, Page};
use crate::panels::TraceView;
use crate::panels::terminal::{PANEL_HEIGHT, TerminalView};
use crate::theme::{self, color};

impl AppView {
    /// Gives the dock and the trace the state of the chat they are about. Called while drawing.
    pub(super) fn follow_chat(&mut self, cx: &mut Context<Self>) {
        // The history is read only while its page is on screen.
        let showing = self.page == Page::Changes;
        self.views
            .changes
            .update(cx, |changes, cx| changes.show(showing, cx));
        if let Page::Thread(index) = self.page
            && let Some(thread) = self.threads.get(index)
        {
            let (agent, changes, summary) = {
                let chat = thread.chat.read(cx);
                (
                    chat.live_agent(),
                    chat.changes().cloned(),
                    chat.change_summary().cloned(),
                )
            };
            self.dock.update(cx, |dock, cx| {
                dock.set_agent(agent, cx);
                dock.set_changes(changes, summary, cx);
            });
        }
        match self.page {
            Page::Trace(index) => {
                let open = self.threads.get(index).map(|thread| {
                    let chat = thread.chat.read(cx);
                    (chat.thread_id().map(str::to_owned), chat.is_running())
                });
                if let (Some(trace), Some((thread, running))) = (&self.trace, open) {
                    trace.update(cx, |trace, cx| trace.set_thread(thread, running, cx));
                }
            }
            // Dropping it ends its reading.
            _ => self.trace = None,
        }
    }

    pub(super) fn show_changes(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Changes;
        cx.notify();
    }

    pub(super) fn show_trace(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.trace = Some(cx.new(|cx| TraceView::new(window, cx)));
        self.page = Page::Trace(index);
        cx.notify();
    }

    /// Shows or hides the terminal. Hiding keeps its shell.
    pub(super) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal_open = !self.terminal_open;
        if self.terminal_open {
            // A shell that has exited makes way for a new one.
            if self
                .terminals
                .get(&self.workspace)
                .is_some_and(|t| t.read(cx).ended())
            {
                self.terminals.remove(&self.workspace);
            }
            let terminal = self.terminal_here(cx);
            window.focus(&terminal.read(cx).focus_handle().clone(), cx);
        } else if let Page::Thread(index) = self.page
            && let Some(thread) = self.threads.get(index)
        {
            window.focus(&thread.chat.focus_handle(cx), cx);
        }
        cx.notify();
    }

    /// This folder's shell, started the first time it is wanted.
    fn terminal_here(&mut self, cx: &mut Context<Self>) -> gpui_kit::Entity<TerminalView> {
        let root = self.workspace.clone();
        self.terminals
            .entry(root.clone())
            .or_insert_with(|| cx.new(|cx| TerminalView::new(&root, cx)))
            .clone()
    }

    /// Starts or stops the folder's dev server, and watches it until it has said where it is or has failed.
    pub(super) fn toggle_dev_server(&mut self, cx: &mut Context<Self>) {
        use vivianne_tools::dev_server::{DEV_SERVERS, Status};
        let id = self.workspace.display().to_string();
        if matches!(
            DEV_SERVERS.status(&id),
            Status::Stopped | Status::Crashed { .. }
        ) {
            let Some(command) = self.views.dev_command.clone() else {
                return;
            };
            // A server that cannot start shows as crashed on its button, so there is nothing more to say here.
            let _ = crate::backend::start_dev_server(&id, &id, &command);
            cx.spawn(async move |app, cx| {
                // What it prints arrives on its own time, so look every half second until it is settled.
                while DEV_SERVERS.status(&id) == Status::Starting {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(500))
                        .await;
                    if app.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
                app.update(cx, |_, cx| cx.notify()).ok();
            })
            .detach();
        } else {
            DEV_SERVERS.stop(&id);
        }
        cx.notify();
    }
}

/// The terminal under the page, when it is shown.
pub(super) fn terminal(app: &mut AppView, cx: &mut Context<AppView>) -> Option<AnyElement> {
    if !app.terminal_open {
        return None;
    }
    let shell = app.terminal_here(cx);
    let beside = if app.sidebar_open {
        super::sidebar::WIDTH
    } else {
        0.0
    };
    shell.update(cx, |shell, cx| shell.set_beside(beside, cx));
    Some(
        div()
            .h(px(PANEL_HEIGHT))
            .flex_none()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(color(theme::palette().hairline))
            .bg(color(theme::palette().recess))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(12.0))
                    .py(px(4.0))
                    .child(theme::label("Terminal"))
                    .child(
                        Button::new("terminal-close")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip("Hide the terminal")
                            .on_click(cx.listener(|app, _, window, cx| {
                                app.toggle_terminal(window, cx);
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().child(shell))
            .into_any_element(),
    )
}
