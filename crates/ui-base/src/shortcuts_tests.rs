//! Shortcuts: how a typed chord is read, what the table holds, what is refused, and that a changed key really fires
//! its action in a window. The saved file is always a temporary one.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{App, AppContext as _, Context, FocusHandle, Focusable, Render, TestAppContext, Window, div};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;

use super::*;
use crate::layout_prefs::Layout;

const WINDOWS: &str = "ctrl";
const MAC: &str = "cmd";

fn temp_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-shortcuts-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let path = dir.join("viv-layout.json");
    let _ = std::fs::remove_file(&path);
    path
}

fn keys_of(layout: &Layout, id: &str) -> String {
    table(layout)
        .into_iter()
        .find(|row| row.id == id)
        .map(|row| row.keys)
        .expect("a row with that id")
}

#[test]
fn mod_is_ctrl_on_windows_and_cmd_on_a_mac() {
    assert_eq!(chord("Mod+Shift+N", WINDOWS).expect("reads").keystroke(), "ctrl-shift-n");
    assert_eq!(chord("Mod+,", MAC).expect("reads").keystroke(), "cmd-,");
}

#[test]
fn a_chord_is_read_in_any_case_and_order_and_kept_in_one_form() {
    let read = chord("shift+mod+n", WINDOWS).expect("reads");
    assert_eq!(read.canonical(), "Mod+Shift+N");
    assert_eq!(read.keystroke(), "ctrl-shift-n");
}

#[test]
fn a_function_key_needs_no_modifier() {
    assert_eq!(chord("F5", WINDOWS).expect("reads").keystroke(), "f5");
}

#[test]
fn an_empty_or_unfinished_chord_is_refused() {
    assert!(chord("", WINDOWS).is_err());
    assert!(chord("Mod+", WINDOWS).is_err());
    assert!(chord("Mod", WINDOWS).is_err());
}

#[test]
fn a_bare_letter_is_refused_so_typing_is_never_taken_over() {
    let why = chord("N", WINDOWS).expect_err("refused");
    assert!(why.contains("Start with"), "{why}");
}

#[test]
fn a_shift_only_chord_is_refused() {
    assert!(chord("Shift+N", WINDOWS).is_err());
}

#[test]
fn an_unknown_word_is_refused_and_named() {
    let why = chord("Mod+Hyper+B", WINDOWS).expect_err("refused");
    assert!(why.contains("Hyper"), "{why}");
    assert!(chord("Mod+Q2", WINDOWS).is_err());
}

#[test]
fn a_modifier_given_twice_is_refused() {
    assert!(chord("Mod+Ctrl+B", WINDOWS).is_err(), "Mod and Ctrl are both Ctrl on Windows");
    assert!(chord("Ctrl+Ctrl+B", WINDOWS).is_err());
}

#[test]
fn the_keys_used_for_editing_text_are_refused() {
    let why = chord("Mod+A", WINDOWS).expect_err("refused");
    assert!(why.contains("text"), "{why}");
    assert!(chord("Mod+Left", WINDOWS).is_err());
    assert!(chord("Mod+A", MAC).is_err());
}

#[test]
fn every_default_in_the_table_reads() {
    for def in CATALOG {
        assert!(chord(def.default, WINDOWS).is_ok(), "{} default {}", def.id, def.default);
    }
}

#[test]
fn the_terminal_toggle_is_in_the_table_on_mod_j() {
    assert_eq!(keys_of(&Layout::default(), "terminal.toggle"), "Mod+J");
    assert_eq!(chord("Mod+J", WINDOWS).expect("reads").keystroke(), "ctrl-j");
}

#[test]
fn a_saved_change_is_what_the_table_shows_and_a_reset_brings_the_default_back() {
    let path = temp_file("change");
    set_keys_at(&path, "chat.new", "Ctrl+Alt+K").expect("saved");
    assert_eq!(keys_of(&crate::layout_prefs::read_at(&path), "chat.new"), "Ctrl+Alt+K");
    reset_at(&path, "chat.new").expect("reset");
    assert_eq!(keys_of(&crate::layout_prefs::read_at(&path), "chat.new"), "Mod+Shift+N");
}

#[test]
fn a_key_already_used_by_another_row_is_refused_and_the_old_key_is_kept() {
    let path = temp_file("taken");
    let why = set_keys_at(&path, "chat.new", "Mod+B").expect_err("refused");
    assert!(why.contains("Show or hide the sidebar"), "{why}");
    assert_eq!(keys_of(&crate::layout_prefs::read_at(&path), "chat.new"), "Mod+Shift+N");
}

#[test]
fn an_invalid_chord_is_refused_and_the_file_is_not_written() {
    let path = temp_file("invalid");
    assert!(set_keys_at(&path, "chat.focus", "Mod+").is_err());
    assert!(!path.exists(), "nothing was saved");
}

#[test]
fn an_unknown_row_is_refused() {
    let path = temp_file("unknown");
    assert!(set_keys_at(&path, "no.such.row", "Mod+K").is_err());
}

#[test]
fn a_saved_key_that_clashes_by_hand_falls_back_to_that_rows_default_only() {
    let path = temp_file("clash");
    std::fs::write(&path, r#"{"shortcuts":{"chat.new":"Mod+B"}}"#).expect("written");
    let layout = crate::layout_prefs::read_at(&path);
    assert_eq!(keys_of(&layout, "chat.new"), "Mod+Shift+N");
    assert_eq!(keys_of(&layout, "sidebar.toggle"), "Mod+B");
}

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
