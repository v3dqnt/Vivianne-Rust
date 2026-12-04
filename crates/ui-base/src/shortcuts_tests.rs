//! That the default keys, and changed ones, really fire their actions in a window.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{App, AppContext as _, Context, FocusHandle, Focusable, Render, TestAppContext, Window, div};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;

use super::*;
use crate::layout_prefs::Layout;

/// Records each time its action fires, and takes the keyboard so the keys reach it.
struct Probe {
    focus: FocusHandle,
    sidebar: Rc<Cell<u32>>,
    terminal: Rc<Cell<u32>>,
}

impl Focusable for Probe {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (sidebar, terminal) = (self.sidebar.clone(), self.terminal.clone());
        div()
            .track_focus(&self.focus)
            .size_full()
            .on_action(move |_: &ToggleSidebar, _, _| sidebar.set(sidebar.get() + 1))
            .on_action(move |_: &ToggleTerminal, _, _| terminal.set(terminal.get() + 1))
    }
}

fn probe_window(cx: &mut TestAppContext) -> (Rc<Cell<u32>>, Rc<Cell<u32>>, &mut gpui::VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let sidebar = Rc::new(Cell::new(0));
    let terminal = Rc::new(Cell::new(0));
    let (s, t) = (sidebar.clone(), terminal.clone());
    let (view, cx) = cx.add_window_view(move |_, cx| Probe {
        focus: cx.focus_handle(),
        sidebar: s,
        terminal: t,
    });
    cx.update(|window, cx| {
        window.activate_window();
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    (sidebar, terminal, cx)
}

#[gpui::test]
fn the_default_keys_fire_their_actions(cx: &mut TestAppContext) {
    let (sidebar, terminal, cx) = probe_window(cx);
    cx.update(|_, cx| bind(cx, &Layout::default(), &Layout::default()));
    cx.simulate_keystrokes("ctrl-b");
    cx.simulate_keystrokes("ctrl-j");
    assert_eq!((sidebar.get(), terminal.get()), (1, 1));
}

#[gpui::test]
fn a_rebound_key_fires_and_the_old_key_no_longer_does(cx: &mut TestAppContext) {
    let (sidebar, _terminal, cx) = probe_window(cx);
    let before = Layout::default();
    let mut after = Layout::default();
    after.shortcuts.insert("sidebar.toggle".to_owned(), "Mod+K".to_owned());
    cx.update(|_, cx| bind(cx, &before, &after));
    cx.simulate_keystrokes("ctrl-b");
    assert_eq!(sidebar.get(), 0, "the old key is off");
    cx.simulate_keystrokes("ctrl-k");
    assert_eq!(sidebar.get(), 1, "the new key fires");
}

#[gpui::test]
fn a_key_changed_back_to_its_default_fires_again(cx: &mut TestAppContext) {
    let (sidebar, _terminal, cx) = probe_window(cx);
    let mut moved = Layout::default();
    moved.shortcuts.insert("sidebar.toggle".to_owned(), "Mod+K".to_owned());
    cx.update(|_, cx| bind(cx, &Layout::default(), &moved));
    cx.update(|_, cx| bind(cx, &moved, &Layout::default()));
    cx.simulate_keystrokes("ctrl-b");
    assert_eq!(sidebar.get(), 1);
}

#[gpui::test]
fn text_still_deletes_in_a_box_after_the_keys_are_rebound(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let mut moved = Layout::default();
    moved.shortcuts.insert("sidebar.toggle".to_owned(), "Mod+K".to_owned());
    cx.update(|cx| bind(cx, &Layout::default(), &moved));
    let (view, cx) = cx.add_window_view(|window, cx| {
        let line = cx.new(|cx| InputState::new(window, cx).default_value("abc"));
        Boxed { line }
    });
    cx.update(|window, cx| {
        window.activate_window();
        view.read(cx).line.clone().update(cx, |line, cx| line.focus(window, cx));
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("end");
    cx.simulate_keystrokes("backspace");
    let text = cx.update(|_, cx| view.read(cx).line.read(cx).value().to_string());
    assert_eq!(text, "ab");
}

struct Boxed {
    line: gpui::Entity<InputState>,
}

impl Render for Boxed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(gpui::px(400.0)).child(Input::new(&self.line))
    }
}
