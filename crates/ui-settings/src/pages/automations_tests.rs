//! An automation row drawn in a test window and clicked. The buttons get fake actions that only record what they were
//! asked, so nothing is saved, switched or deleted.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};
use vivianne_runtime::automation::Automation;

use super::{Actions, problem_key, row};
use crate::values::{Shared, Values};

type Calls = Rc<RefCell<Vec<String>>>;

struct Page {
    values: Shared,
    actions: Actions,
    automation: Automation,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(600.0))
            .child(row(&self.automation, &self.values, &self.actions))
    }
}

fn automation(id: &str) -> Automation {
    Automation {
        id: id.to_owned(),
        name: "Morning".into(),
        prompt: "Summarise what changed".into(),
        cron: "0 9 * * *".into(),
        enabled: true,
        last_run: None,
        next_run: None,
        created_at: 0,
        steps: Vec::new(),
        folder: None,
        glob: None,
        seen: None,
    }
}

/// Draws one enabled automation whose Turn off gives back `save_reply`. Returns the shared values, what Turn off
/// was asked, and what Delete was asked.
fn open(
    cx: &mut TestAppContext,
    save_reply: Result<(), String>,
) -> (Shared, Calls, Calls, &mut VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    let toggled: Calls = Rc::new(RefCell::new(Vec::new()));
    let deleted: Calls = Rc::new(RefCell::new(Vec::new()));
    let actions = Actions {
        set_enabled: Rc::new({
            let toggled = toggled.clone();
            move |id: &str, on: bool| {
                toggled.borrow_mut().push(format!("{id}:{on}"));
                save_reply.clone()
            }
        }),
        delete: Rc::new({
            let deleted = deleted.clone();
            move |id: &str| {
                deleted.borrow_mut().push(id.to_owned());
                Ok::<(), String>(())
            }
        }),
    };
    // A dialog (the Delete confirm) needs the window's Root, as in the app.
    let (_view, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Page {
            values: values.clone(),
            actions,
            automation: automation("auto-1"),
        });
        gpui_kit::base::Root::new(view, window, cx)
    });
    cx.run_until_parked();
    (values, toggled, deleted, cx)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn turning_one_off_that_could_not_be_saved_says_why(cx: &mut TestAppContext) {
    let (values, toggled, _deleted, cx) = open(cx, Err("could not save the automation".to_owned()));
    click(cx, "automation-toggle");
    assert_eq!(*toggled.borrow(), vec!["auto-1:false".to_owned()]);
    assert_eq!(
        values
            .borrow()
            .key_drafts
            .get(&problem_key("auto-1"))
            .map(String::as_str),
        Some("could not save the automation"),
        "the reason is kept for the row"
    );
    assert!(
        cx.debug_bounds("automation-error").is_some(),
        "the reason is drawn under the automation"
    );
}

#[gpui::test]
fn deleting_asks_before_anything_is_deleted(cx: &mut TestAppContext) {
    let (_values, _toggled, deleted, cx) = open(cx, Ok(()));
    click(cx, "automation-delete");
    assert!(deleted.borrow().is_empty(), "nothing is deleted until the person confirms");
}
