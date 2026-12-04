//! What the keyboard shortcuts do in the window: each action of the table is carried out here, in the window it was
//! pressed in. The keys themselves are bound in `vivianne_ui_base::shortcuts`.

use gpui_kit::{Context, Div, Focusable as _, InteractiveElement as _, Window};
use vivianne_ui_base::shortcuts::{
    FocusMessage, NewChat, OpenSettings, StopAgent, SwitchProject1, SwitchProject2, SwitchProject3,
    SwitchProject4, SwitchProject5, SwitchProject6, SwitchProject7, SwitchProject8, SwitchProject9,
    ToggleSidebar, ToggleTerminal,
};

use super::{AppView, Page};
use crate::chat::ChatView;
use crate::settings;

/// Hangs every action of the table on the window's root, so a key pressed anywhere in it reaches the action.
pub(super) fn wire(root: Div, cx: &mut Context<AppView>) -> Div {
    root.on_action(cx.listener(|app, _: &ToggleSidebar, _, cx| app.toggle_sidebar(cx)))
        .on_action(cx.listener(|app, _: &ToggleTerminal, window, cx| app.toggle_terminal(window, cx)))
        .on_action(cx.listener(|app, _: &OpenSettings, window, cx| {
            settings::open(window, cx, crate::chat::memory_settings::port(&app.workspace))
        }))
        .on_action(cx.listener(|app, _: &NewChat, window, cx| app.new_thread(window, cx)))
        .on_action(cx.listener(|app, _: &FocusMessage, window, cx| app.focus_message(window, cx)))
        .on_action(cx.listener(|app, _: &StopAgent, _, cx| app.stop_agent(cx)))
        .on_action(cx.listener(|app, _: &SwitchProject1, window, cx| app.switch_to_project(0, window, cx)))
        .on_action(cx.listener(|app, _: &SwitchProject2, window, cx| app.switch_to_project(1, window, cx)))
        .on_action(cx.listener(|app, _: &SwitchProject3, window, cx| app.switch_to_project(2, window, cx)))
        .on_action(cx.listener(|app, _: &SwitchProject4, window, cx| app.switch_to_project(3, window, cx)))
        .on_action(cx.listener(|app, _: &SwitchProject5, window, cx| app.switch_to_project(4, window, cx)))
        .on_action(cx.listener(|app, _: &SwitchProject6, window, cx| app.switch_to_project(5, window, cx)))
        .on_action(cx.listener(|app, _: &SwitchProject7, window, cx| app.switch_to_project(6, window, cx)))
        .on_action(cx.listener(|app, _: &SwitchProject8, window, cx| app.switch_to_project(7, window, cx)))
        .on_action(cx.listener(|app, _: &SwitchProject9, window, cx| app.switch_to_project(8, window, cx)))
}

impl AppView {
    /// Puts the cursor in the open chat's message box; with no chat open, starts one.
    pub(super) fn focus_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Page::Thread(index) = self.page
            && let Some(thread) = self.threads.get(index)
        {
            window.focus(&thread.chat.focus_handle(cx), cx);
        } else {
            self.new_thread(window, cx);
        }
    }

    /// Stops the run in the open chat, if it is running.
    pub(super) fn stop_agent(&mut self, cx: &mut Context<Self>) {
        if let Page::Thread(index) = self.page
            && let Some(thread) = self.threads.get(index)
        {
            thread.chat.update(cx, ChatView::cancel);
        }
    }

    /// Goes to the project at `index` in the workspace menu's order. Nothing happens when there is no such project.
    pub(super) fn switch_to_project(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(folder) = self.folders.get(index).cloned() {
            self.show_workspace(folder, window, cx);
        }
    }
}
