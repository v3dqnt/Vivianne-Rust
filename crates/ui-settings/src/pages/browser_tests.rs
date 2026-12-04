//! The Allowed sites row drawn in a test window and clicked. The current limit and the save are passed in, so these
//! tests never read or write the real settings; they only record what Save asked to store.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};

use super::domains_row;
use crate::values::{Shared, Values};

/// The limit the person has set, as the test pretends it is stored.
const CURRENT: &str = "example.com, *.example.org";

type Saved = Rc<RefCell<Vec<String>>>;

struct Row {
    values: Shared,
    saved: Saved,
}

impl Render for Row {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let saved = self.saved.clone();
        div().w(px(700.0)).child(domains_row(
            &self.values,
            CURRENT.to_owned(),
            move |text, _cx| saved.borrow_mut().push(text.to_owned()),
            window,
            cx,
        ))
    }
}

/// Draws the row in a test window and returns what Save will record.
fn open(cx: &mut TestAppContext) -> (Saved, &mut VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    let saved: Saved = Rc::new(RefCell::new(Vec::new()));
    let (_view, cx) = cx.add_window_view(|_, _| Row {
        values,
        saved: saved.clone(),
    });
    cx.run_until_parked();
    (saved, cx)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn saving_without_typing_keeps_the_limit_that_is_set(cx: &mut TestAppContext) {
    let (saved, cx) = open(cx);
    click(cx, "browser-domains-save");
    assert_eq!(*saved.borrow(), vec![CURRENT.to_owned()]);
}

#[gpui::test]
fn saving_after_typing_saves_what_was_typed(cx: &mut TestAppContext) {
    let (saved, cx) = open(cx);
    click(cx, "browser-domains-input");
    cx.simulate_keystrokes("end");
    for _ in 0..40 {
        cx.simulate_keystrokes("backspace");
    }
    cx.simulate_input("shop.example.org");
    click(cx, "browser-domains-save");
    assert_eq!(*saved.borrow(), vec!["shop.example.org".to_owned()]);
}

#[gpui::test]
fn saving_after_clearing_the_box_saves_an_empty_list(cx: &mut TestAppContext) {
    let (saved, cx) = open(cx);
    click(cx, "browser-domains-input");
    cx.simulate_keystrokes("end");
    for _ in 0..40 {
        cx.simulate_keystrokes("backspace");
    }
    click(cx, "browser-domains-save");
    assert_eq!(*saved.borrow(), vec![String::new()]);
}
