//! The API keys group drawn in a test window.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, TestAppContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};

use super::view;
use crate::provider_state::Pane;
use crate::values::{Shared, Values};

struct Group(Shared);

impl Render for Group {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(700.0)).child(view(&self.0, window, cx))
    }
}

#[gpui::test]
fn the_key_editor_opens_under_the_provider_it_was_asked_for(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    values.borrow_mut().providers.pane = Pane::Cloud("anthropic".to_owned());
    let (_view, cx) = cx.add_window_view(|_, _| Group(values));
    cx.run_until_parked();

    let asked = cx.debug_bounds("provider-row-anthropic").expect("its row");
    let next = cx.debug_bounds("provider-row-openai").expect("the row after");
    let editor = cx.debug_bounds("key-editor").expect("the editor");
    assert!(
        editor.top() >= asked.bottom() && editor.bottom() <= next.top(),
        "asked at {asked:?}, editor at {editor:?}, next row at {next:?}"
    );
}
