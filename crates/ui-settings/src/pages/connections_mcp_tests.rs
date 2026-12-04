//! The MCP server add box drawn in a test window and clicked. The add action is passed in, so these tests record what
//! was asked and never start a server. The address is an example.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};
use vivianne_tools::mcp::McpServerConfig;

use super::{AddServer, MCP_ADD, MCP_ERROR, add_form, settle_add};
use crate::values::{Shared, Values};

const ADDRESS: &str = "https://mcp.example.com/mcp";

type Asked = Rc<RefCell<Vec<String>>>;

struct Row {
    values: Shared,
    asked: Asked,
}

impl Render for Row {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let asked = self.asked.clone();
        let add: AddServer = Rc::new(
            move |config: McpServerConfig, _cx: &mut gpui_kit::App| {
                asked.borrow_mut().push(config.name);
            },
        );
        div().w(px(700.0)).child(add_form(&self.values, add, window, cx))
    }
}

/// Draws the add box in a test window; returns the names of the servers asked for and the values it reads.
fn open(cx: &mut TestAppContext) -> (Asked, Shared, &mut VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    let asked: Asked = Rc::new(RefCell::new(Vec::new()));
    let (_view, cx) = cx.add_window_view(|_, _| Row {
        values: values.clone(),
        asked: asked.clone(),
    });
    cx.run_until_parked();
    (asked, values, cx)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

fn type_into(cx: &mut VisualTestContext, selector: &'static str, text: &str) {
    click(cx, selector);
    cx.simulate_input(text);
    cx.run_until_parked();
}

#[gpui::test]
fn adding_asks_for_the_server_named_for_its_address(cx: &mut TestAppContext) {
    let (asked, _values, cx) = open(cx);
    type_into(cx, "mcp-address", ADDRESS);
    click(cx, "mcp-add");
    assert_eq!(*asked.borrow(), vec!["mcp-example-com".to_owned()]);
}

#[gpui::test]
fn the_address_stays_in_its_box_while_the_add_is_tried(cx: &mut TestAppContext) {
    let (_asked, values, cx) = open(cx);
    type_into(cx, "mcp-address", ADDRESS);
    click(cx, "mcp-add");
    assert_eq!(
        values.borrow().key_drafts.get(MCP_ADD),
        Some(&ADDRESS.to_owned())
    );
}

#[test]
fn a_failed_add_keeps_the_address_and_says_why() {
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    values
        .borrow_mut()
        .key_drafts
        .insert(MCP_ADD.to_owned(), ADDRESS.to_owned());
    settle_add(&values, &Err("no tools".to_owned()));
    let v = values.borrow();
    assert_eq!(v.key_drafts.get(MCP_ADD), Some(&ADDRESS.to_owned()));
    assert_eq!(v.key_drafts.get(MCP_ERROR), Some(&"no tools".to_owned()));
}

#[test]
fn a_server_that_was_added_takes_its_address_out_of_the_box() {
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    values
        .borrow_mut()
        .key_drafts
        .insert(MCP_ADD.to_owned(), ADDRESS.to_owned());
    settle_add(&values, &Ok(3));
    assert_eq!(values.borrow().key_drafts.get(MCP_ADD), None);
}
