//! The Install and Remove buttons of a component drawn in a test window and clicked. Nothing is installed or removed;
//! the button only says so.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};

use super::row;
use crate::values::{ComponentEntry, Shared, Values};

struct Card {
    values: Shared,
    entry: ComponentEntry,
}

impl Render for Card {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(700.0)).child(row(&self.values, 0, &self.entry))
    }
}

/// Draws one component in a test window; returns the values the row reads.
fn open(cx: &mut TestAppContext, installed: bool) -> (Shared, &mut gpui::VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let entry = ComponentEntry {
        id: "x".into(),
        name: "X".into(),
        size: "1 MB".into(),
        desc: String::new(),
        installed,
        running: false,
        progress: None,
        note: None,
    };
    let values: Shared = Rc::new(RefCell::new(Values {
        components: vec![entry.clone()],
        ..Values::default()
    }));
    let (_view, cx) = cx.add_window_view(|_, _| Card {
        values: values.clone(),
        entry,
    });
    cx.run_until_parked();
    (values, cx)
}

fn click(cx: &mut gpui::VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn installing_marks_nothing_and_says_it_is_not_available_yet(cx: &mut TestAppContext) {
    let (values, cx) = open(cx, false);
    click(cx, "component-action-0");
    assert!(!values.borrow().components[0].installed);
    assert_eq!(
        values.borrow().key_drafts.get("component-msg-x"),
        Some(&"Installing from this page is not available yet.".to_owned())
    );
}

#[gpui::test]
fn removing_keeps_it_installed_and_says_it_is_not_available_yet(cx: &mut TestAppContext) {
    let (values, cx) = open(cx, true);
    click(cx, "component-action-0");
    assert!(values.borrow().components[0].installed);
    assert_eq!(
        values.borrow().key_drafts.get("component-msg-x"),
        Some(&"Removing from this page is not available yet.".to_owned())
    );
}
