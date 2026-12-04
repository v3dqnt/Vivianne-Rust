//! The Check for updates button drawn in a test window and clicked. No update server is asked; the button only says so.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};

use super::{status_row, status_text};
use crate::values::{Shared, Values};

struct Row {
    values: Shared,
}

impl Render for Row {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(700.0)).child(status_row(&self.values))
    }
}

#[gpui::test]
fn checking_for_updates_says_it_is_not_available_yet(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    let (_view, cx) = cx.add_window_view(|_, _| Row {
        values: values.clone(),
    });
    cx.run_until_parked();
    let bounds = cx
        .debug_bounds("update-check-box")
        .expect("the Check for updates button");
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        status_text(&values.borrow().update_status),
        "Checking for updates is not available yet."
    );
}
