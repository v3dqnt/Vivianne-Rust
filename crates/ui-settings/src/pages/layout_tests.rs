//! A shortcut row drawn in a test window and typed into. The store is an in-memory layout that uses the real checks,
//! so a refused chord is refused here as it is in the app, and nothing reads or writes the real `~/.viv`.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};
use vivianne_ui_base::layout_prefs::Layout;
use vivianne_ui_base::shortcuts;

use super::{Store, shortcut_row};
use crate::values::{Shared, Shortcut, Values};

type Held = Rc<RefCell<Layout>>;

struct Row {
    values: Shared,
    store: Store,
}

impl Render for Row {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(760.0))
            .child(shortcut_row(&self.values, "chat.new", &self.store, window, cx))
    }
}

/// A store over `held` that checks and saves the way the app does, without the app's file or keymap.
fn in_memory(held: &Held) -> Store {
    let (set, reset) = (held.clone(), held.clone());
    Store {
        set: Rc::new(move |id, text, _cx| shortcuts::set_keys_in(&mut set.borrow_mut(), id, text)),
        reset: Rc::new(move |id, _cx| {
            reset.borrow_mut().shortcuts.remove(id);
            Ok(())
        }),
    }
}

fn values_with_the_table(layout: &Layout) -> Shared {
    let mut values = Values::default();
    values.shortcuts = shortcuts::table(layout)
        .into_iter()
        .map(|row| Shortcut {
            id: row.id.to_owned(),
            label: row.label.to_owned(),
            group: row.group.to_owned(),
            default_keys: row.default.to_owned(),
            keys: row.keys,
        })
        .collect();
    Rc::new(RefCell::new(values))
}

fn open<'a>(cx: &'a mut TestAppContext, held: &Held) -> &'a mut VisualTestContext {
    cx.update(gpui_kit::component::init);
    let values = values_with_the_table(&held.borrow());
    let store = in_memory(held);
    let (_view, cx) = cx.add_window_view(|_, _| Row { values, store });
    cx.run_until_parked();
    cx
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

/// Replaces what is in the row's box with `text`.
fn type_instead(cx: &mut VisualTestContext, text: &str) {
    click(cx, "shortcut-input-chat.new");
    cx.simulate_keystrokes("end");
    for _ in 0..40 {
        cx.simulate_keystrokes("backspace");
    }
    cx.simulate_input(text);
    cx.run_until_parked();
}

fn held_default() -> Held {
    Rc::new(RefCell::new(Layout::default()))
}

#[gpui::test]
fn a_refused_chord_keeps_the_old_keys_and_the_reason_is_shown(cx: &mut TestAppContext) {
    let held = held_default();
    let cx = open(cx, &held);
    type_instead(cx, "Mod+");
    click(cx, "shortcut-set-chat.new");
    assert!(cx.debug_bounds("shortcut-error-chat.new").is_some(), "the reason is shown under the row");
    assert!(held.borrow().shortcuts.is_empty(), "the old keys are kept");
}

#[gpui::test]
fn a_chord_used_by_another_row_is_refused_and_the_row_named(cx: &mut TestAppContext) {
    let held = held_default();
    let cx = open(cx, &held);
    type_instead(cx, "Mod+B");
    click(cx, "shortcut-set-chat.new");
    assert!(cx.debug_bounds("shortcut-error-chat.new").is_some());
    assert!(held.borrow().shortcuts.is_empty(), "nothing else changed");
}

#[gpui::test]
fn a_free_chord_is_saved_and_no_reason_is_shown(cx: &mut TestAppContext) {
    let held = held_default();
    let cx = open(cx, &held);
    type_instead(cx, "Mod+K");
    click(cx, "shortcut-set-chat.new");
    assert_eq!(held.borrow().shortcuts.get("chat.new").map(String::as_str), Some("Mod+K"));
    assert!(cx.debug_bounds("shortcut-error-chat.new").is_none());
}

#[gpui::test]
fn reset_brings_the_default_back(cx: &mut TestAppContext) {
    let held = held_default();
    let cx = open(cx, &held);
    type_instead(cx, "Mod+K");
    click(cx, "shortcut-set-chat.new");
    click(cx, "shortcut-reset-chat.new");
    assert!(held.borrow().shortcuts.get("chat.new").is_none());
}
