//! The Test search button drawn in a test window and clicked. Nothing is searched; the button only says so.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};

use super::search_test_row;
use crate::values::{Shared, Values};

struct Row {
    values: Shared,
}

impl Render for Row {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(700.0)).child(search_test_row(&self.values))
    }
}

#[gpui::test]
fn testing_a_search_says_it_is_not_available_yet(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let values: Shared = Rc::new(RefCell::new(Values {
        search_active: "DuckDuckGo".into(),
        ..Values::default()
    }));
    let (_view, cx) = cx.add_window_view(|_, _| Row {
        values: values.clone(),
    });
    cx.run_until_parked();
    let bounds = cx
        .debug_bounds("search-test-box")
        .expect("the Test search button");
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        values.borrow().search_test.as_deref(),
        Some("Testing a search is not available yet.")
    );
}
