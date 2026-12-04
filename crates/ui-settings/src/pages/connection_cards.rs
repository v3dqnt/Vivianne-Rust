//! The app cards of the Connections page: each app's name, how it signs in, and the boxes it asks for when it connects.

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::base::{Disableable as _, h_flex};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{Styled, div};

use super::connections::auth_label;
use crate::theme::{self, color};
use crate::values::{AUTH_BOT, AUTH_TOKEN, AppEntry, Shared, Values};
use crate::widgets::{keyed_input_with, keyed_secret_with, muted, strong};
use vivianne_tools::connections::catalog;

/// Set in the drafts to the id of the app whose boxes are open.
pub(super) const OPEN_KEY: &str = "conn-open";

/// Where a box's text is kept while its form is open.
fn box_key(app_id: &str, field: &str) -> String {
    format!("conn-field-{app_id}-{field}")
}

/// Empties the boxes of an app, so a form never shows what was typed for another attempt.
fn clear_boxes(values: &mut Values, id: &str) {
    for field in catalog::find(id).map_or(&[][..], |a| a.fields) {
        values.key_drafts.remove(&box_key(id, field.key));
    }
}

/// Connects an app with the text of its boxes, or with none for an app that signs in through a browser.
pub(super) type Connect = Rc<dyn Fn(String, Option<HashMap<String, String>>, &mut gpui_kit::App)>;

/// Asks the backend to connect an app, and records what it answered in the app's entry.
pub(super) fn start_connect(
    values: &Shared,
    id: String,
    fields: Option<HashMap<String, String>>,
    cx: &mut gpui_kit::App,
) {
    if let Some(app) = values.borrow_mut().apps.iter_mut().find(|a| a.id == id) {
        app.pending = true;
        app.error.clear();
    }
    let after = values.clone();
    let work_id = id.clone();
    crate::backend::run(
        cx,
        async move { vivianne_tools::connections::connect(work_id, fields).await },
        move |result, cx| {
            {
                let mut v = after.borrow_mut();
                if let Some(app) = v.apps.iter_mut().find(|a| a.id == id) {
                    app.pending = false;
                    match result {
                        Ok(done) => {
                            app.connected = true;
                            app.account = done.account;
                        }
                        Err(e) => app.error = e,
                    }
                }
                v.key_drafts.remove(OPEN_KEY);
                clear_boxes(&mut v, &id);
            }
            cx.refresh_windows();
        },
    );
    cx.refresh_windows();
}

pub(super) fn app_card(
    values: &Shared,
    index: usize,
    app: &AppEntry,
    tile: gpui_kit::AnyElement,
    connect: &Connect,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) -> gpui_kit::AnyElement {
    let needs_token = matches!(app.auth, AUTH_TOKEN | AUTH_BOT);
    let open = values
        .borrow()
        .key_drafts
        .get(OPEN_KEY)
        .is_some_and(|o| *o == app.id);
    let (id, handle) = (app.id.clone(), values.clone());
    let label = if app.pending {
        "Connecting…"
    } else if app.connected {
        "Disconnect"
    } else {
        "Connect"
    };
    let connected = app.connected;
    let connect_form = connect.clone();
    let connect = connect.clone();
    let action_sel = format!("app-action-{}", app.id);
    let button = Button::new(("app", index))
        .label(label)
        .small()
        .disabled(app.pending)
        .on_click(move |_, _, cx| {
            if connected {
                let (after, gone) = (handle.clone(), id.clone());
                crate::backend::run(
                    cx,
                    async move { vivianne_tools::connections::disconnect(gone).await },
                    move |_, cx| super::connections::sync_apps(&after, cx),
                );
                if let Some(a) = handle.borrow_mut().apps.get_mut(index) {
                    a.connected = false;
                }
                cx.refresh_windows();
            } else if needs_token {
                let mut v = handle.borrow_mut();
                v.key_drafts.insert(OPEN_KEY.to_owned(), id.clone());
                clear_boxes(&mut v, &id);
                drop(v);
                cx.refresh_windows();
            } else {
                connect(id.clone(), None, cx);
            }
        });
    let button = if connected {
        button.outline()
    } else {
        button
    };
    let status = if app.connected {
        Some(
            h_flex()
                .gap(gpui_kit::px(6.0))
                .items_center()
                .child(
                    div()
                        .size(gpui_kit::px(7.0))
                        .rounded_full()
                        .bg(color(theme::palette().success)),
                )
                .child(muted(app.account.clone().map_or_else(
                    || "Connected".to_owned(),
                    |a| format!("Connected as {a}"),
                ))),
        )
    } else {
        None
    };
    let mut card = div()
        .flex()
        .flex_col()
        .gap(gpui_kit::px(10.0))
        .p(gpui_kit::px(14.0))
        .min_w_0()
        .rounded(gpui_kit::px(theme::RADIUS_SURFACE))
        .bg(color(theme::palette().surface_1))
        .debug_selector(move || format!("app-card-{}", app.id))
        .child(
            h_flex()
                .gap(gpui_kit::px(10.0))
                .items_center()
                .child(tile)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(strong(app.name.clone()))
                        .child(
                            div()
                                .text_size(vivianne_ui_base::theme::rem(theme::TEXT_XS))
                                .text_color(color(theme::palette().ink_subtle))
                                .child(auth_label(app.auth)),
                        ),
                ),
        )
        .child(
            div()
                .flex_1()
                .text_size(vivianne_ui_base::theme::rem(theme::TEXT_SM))
                .text_color(color(theme::palette().ink_muted))
                .line_clamp(3)
                .child(app.desc.clone()),
        );
    if !app.error.is_empty() {
        card = card.child(
            div()
                .text_size(vivianne_ui_base::theme::rem(theme::TEXT_XS))
                .text_color(color(theme::palette().danger))
                .child(app.error.clone()),
        );
    }
    if open && needs_token && !app.connected {
        let fields = catalog::find(&app.id).map_or(&[][..], |a| a.fields);
        let mut boxes = Vec::new();
        for field in fields {
            let key = box_key(&app.id, field.key);
            let value = values
                .borrow()
                .key_drafts
                .get(&key)
                .cloned()
                .unwrap_or_default();
            let set_key = key.clone();
            let set = move |v: &mut Values, x: String| {
                v.key_drafts.insert(set_key.clone(), x);
            };
            let input = if field.secret {
                keyed_secret_with(key.clone(), values, value, set, field.placeholder, window, cx)
            } else {
                keyed_input_with(key.clone(), values, value, set, field.placeholder, window, cx)
            };
            let box_sel = format!("app-box-{}-{}", app.id, field.key);
            boxes.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(muted(field.label))
                    .child(div().debug_selector(move || box_sel.clone()).child(input)),
            );
        }
        let keys: Vec<(&'static str, &'static str)> =
            fields.iter().map(|f| (f.key, f.label)).collect();
        let go_sel = format!("app-go-{}", app.id);
        let (go, id, cancel) = (values.clone(), app.id.clone(), values.clone());
        card = card
            .child(muted(app.help.clone()))
            .children(boxes)
            .child(
                h_flex()
                    .gap(gpui_kit::px(6.0))
                    .child(
                        div().debug_selector(move || go_sel.clone()).child(
                            Button::new(("app-go", index))
                                .small()
                                .label("Connect")
                                .on_click(move |_, _, cx| {
                                    let mut asked = HashMap::new();
                                    let mut missing = Vec::new();
                                    {
                                        let v = go.borrow();
                                        for &(key, label) in &keys {
                                            let text = v
                                                .key_drafts
                                                .get(&box_key(&id, key))
                                                .map(|t| t.trim().to_owned())
                                                .unwrap_or_default();
                                            if text.is_empty() {
                                                missing.push(label);
                                            } else {
                                                asked.insert(key.to_owned(), text);
                                            }
                                        }
                                    }
                                    if !missing.is_empty() {
                                        // Nothing is sent and every box keeps its text.
                                        if let Some(a) = go.borrow_mut().apps.iter_mut().find(|a| a.id == id) {
                                            a.error = format!("Paste the {}.", missing.join(" and "));
                                        }
                                        cx.refresh_windows();
                                        return;
                                    }
                                    connect_form(id.clone(), Some(asked), cx);
                                }),
                        ),
                    )
                    .child(
                        Button::new(("app-cancel", index))
                            .ghost()
                            .small()
                            .label("Cancel")
                            .on_click(move |_, _, cx| {
                                cancel.borrow_mut().key_drafts.remove(OPEN_KEY);
                                cx.refresh_windows();
                            }),
                    ),
            );
    } else {
        card = card.child(
            h_flex()
                .justify_between()
                .items_center()
                .gap(gpui_kit::px(8.0))
                .child(div().min_w_0().children(status))
                .child(div().debug_selector(move || action_sel.clone()).child(button)),
        );
    }
    card.into_any_element()
}

#[cfg(test)]
#[path = "connection_cards_tests.rs"]
mod tests;
