//! The app cards drawn in a test window and clicked. The connect action is passed in, so these tests record what Connect
//! asked for; they never reach the backend, the network or the real settings. Every app here is an example.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};

use super::{Connect, app_card};
use crate::values::{AUTH_BOT, AUTH_TOKEN, AppEntry, Shared, Values};

type Asked = Rc<RefCell<Vec<(String, Option<HashMap<String, String>>)>>>;

struct Card {
    values: Shared,
    app: AppEntry,
    asked: Asked,
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let asked = self.asked.clone();
        let connect: Connect = Rc::new(
            move |id: String, fields: Option<HashMap<String, String>>, _cx: &mut gpui_kit::App| {
                asked.borrow_mut().push((id, fields));
            },
        );
        div().w(px(700.0)).child(app_card(
            &self.values,
            0,
            &self.app,
            div().size(px(36.0)).into_any_element(),
            &connect,
            window,
            cx,
        ))
    }
}

fn app(id: &str, name: &str, auth: u8) -> AppEntry {
    AppEntry {
        id: id.into(),
        name: name.into(),
        category: "Test".into(),
        auth,
        account: None,
        connected: false,
        pending: false,
        desc: String::new(),
        help: String::new(),
        help_url: String::new(),
        error: String::new(),
        domain: "example.com".into(),
    }
}

/// Draws one card in a test window; returns what Connect will record and the values the card reads.
fn open(cx: &mut TestAppContext, app: AppEntry) -> (Asked, Shared, &mut VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    let asked: Asked = Rc::new(RefCell::new(Vec::new()));
    let (_view, cx) = cx.add_window_view(|_, _| Card {
        values: values.clone(),
        app,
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
fn github_asks_for_its_one_box_and_sends_it(cx: &mut TestAppContext) {
    let (asked, _values, cx) = open(cx, app("github", "GitHub", AUTH_TOKEN));
    click(cx, "app-action-github");
    type_into(cx, "app-box-github-token", "ghp_example");
    click(cx, "app-go-github");
    assert_eq!(
        *asked.borrow(),
        vec![(
            "github".to_owned(),
            Some(HashMap::from([("token".to_owned(), "ghp_example".to_owned())]))
        )]
    );
}

#[gpui::test]
fn whatsapp_has_a_box_for_each_field_and_sends_both(cx: &mut TestAppContext) {
    let (asked, _values, cx) = open(cx, app("whatsapp", "WhatsApp", AUTH_BOT));
    click(cx, "app-action-whatsapp");
    type_into(cx, "app-box-whatsapp-token", "EAAG-example");
    type_into(cx, "app-box-whatsapp-phone_number_id", "1098example");
    click(cx, "app-go-whatsapp");
    assert_eq!(
        *asked.borrow(),
        vec![(
            "whatsapp".to_owned(),
            Some(HashMap::from([
                ("token".to_owned(), "EAAG-example".to_owned()),
                ("phone_number_id".to_owned(), "1098example".to_owned()),
            ]))
        )]
    );
}

#[gpui::test]
fn whatsapp_with_a_box_empty_asks_for_nothing_and_keeps_what_was_typed(cx: &mut TestAppContext) {
    let (asked, values, cx) = open(cx, app("whatsapp", "WhatsApp", AUTH_BOT));
    click(cx, "app-action-whatsapp");
    type_into(cx, "app-box-whatsapp-token", "EAAG-example");
    click(cx, "app-go-whatsapp");
    assert!(asked.borrow().is_empty(), "asked {:?}", asked.borrow());
    assert_eq!(
        values.borrow().key_drafts.get("conn-field-whatsapp-token"),
        Some(&"EAAG-example".to_owned())
    );
}
