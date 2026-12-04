//! The Fallback models box drawn in a test window and clicked. The save is passed in, so these tests never write the
//! real settings; they record the list that Add asked to save.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::prelude::*;
use gpui_kit::{App, IntoElement, Render, Window, div, px};

use super::fallback_add_row;
use crate::values::{FallbackModel, Shared, Values};

/// Each list that was asked to be saved, as `provider/model-id` labels.
type Saved = Rc<RefCell<Vec<Vec<String>>>>;

struct Row {
    values: Shared,
    saved: Saved,
}

impl Render for Row {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let saved = self.saved.clone();
        div().w(px(700.0)).child(fallback_add_row(
            &self.values,
            move |models: &[FallbackModel], _cx: &mut App| {
                saved.borrow_mut().push(models.iter().map(FallbackModel::label).collect());
            },
            window,
            cx,
        ))
    }
}

/// Draws the row with no fallbacks saved yet, and returns what Add would record and the values it edits.
fn open(cx: &mut TestAppContext) -> (Shared, Saved, &mut VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    let saved: Saved = Rc::new(RefCell::new(Vec::new()));
    let (_view, cx) = cx.add_window_view(|_, _| Row {
        values: values.clone(),
        saved: saved.clone(),
    });
    cx.run_until_parked();
    (values, saved, cx)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

fn type_and_add(cx: &mut VisualTestContext, text: &str) {
    click(cx, "fallback-input");
    cx.simulate_input(text);
    click(cx, "fallback-add");
}

#[gpui::test]
fn adding_a_typed_model_saves_the_whole_list(cx: &mut TestAppContext) {
    let (values, saved, cx) = open(cx);
    type_and_add(cx, "openai/gpt-5-nano");
    assert_eq!(*saved.borrow(), vec![vec!["openai/gpt-5-nano".to_owned()]]);
    assert!(!values.borrow().key_drafts.contains_key("fallback-add"));
}

#[gpui::test]
fn a_model_id_may_contain_slashes(cx: &mut TestAppContext) {
    let (_values, saved, cx) = open(cx);
    type_and_add(cx, "openrouter/meta/llama-3");
    assert_eq!(*saved.borrow(), vec![vec!["openrouter/meta/llama-3".to_owned()]]);
}

#[gpui::test]
fn a_text_without_a_provider_is_refused_and_kept_in_the_box(cx: &mut TestAppContext) {
    let (values, saved, cx) = open(cx);
    type_and_add(cx, "gpt-5-nano");
    assert!(saved.borrow().is_empty());
    assert!(values.borrow().fallback_error.is_some());
    assert_eq!(values.borrow().key_drafts.get("fallback-add").map(String::as_str), Some("gpt-5-nano"));
}
