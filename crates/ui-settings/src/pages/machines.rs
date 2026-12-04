//! Machines: other computers this app works with over SSH. Each runs a Vivianne server that owns its threads and
//! agent runs, so work continues when this app closes; this page saves the machines, shows how each connection is
//! and reconnects it. Authentication stays with OpenSSH: no password is asked for or kept here.

use std::path::PathBuf;
use std::sync::Mutex;

use gpui_kit::base::h_flex;
use gpui_kit::component::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage};
use gpui_kit::prelude::*;
use gpui_kit::{SharedString, Styled, div};
use vivianne_remote::catalog;
use vivianne_remote::client::{Hub, View};

use crate::values::Shared;
use crate::widgets::{checked_input, error_text, keyed_input, mono, muted, strong};
use vivianne_ui_base::settings::machines::{self as saved, target_problem};

const TARGET: &str = "machine-target";
const LABEL: &str = "machine-label";

/// The last problem with adding or changing a machine, shown under the form.
static PROBLEM: Mutex<String> = Mutex::new(String::new());

fn set_problem(text: String) {
    *PROBLEM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = text;
}

fn problem() -> String {
    PROBLEM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// The connections change on their own, so the page looks again a moment after something is done.
fn refresh_soon(cx: &mut gpui_kit::App) {
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(1500))
            .await;
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

pub fn page(values: &Shared) -> SettingPage {
    let add = values.clone();
    SettingPage::new("Machines")
        .icon(IconName::Globe)
        .description("Other computers you reach over SSH. Each runs its own Vivianne server, so its work keeps going when this app is closed or the network drops. Sign-in, host keys and jump hosts stay with OpenSSH and your ~/.ssh/config.")
        .group(
            SettingGroup::new()
                .title("Add a machine")
                .description("An ssh alias, user@host, or ssh://user@host:2222. Never a password. The remote needs `viv` installed: run `viv machine install <label>` from a terminal to put it there (it asks first).")
                .item(SettingItem::render(move |_o, window, cx| {
                    let values = add.clone();
                    let target = checked_input(
                        TARGET,
                        &values,
                        |v| v.key_drafts.get(TARGET).cloned().unwrap_or_default(),
                        |v, x| {
                            v.key_drafts.insert(TARGET.to_owned(), x);
                        },
                        "workbox, or me@host",
                        target_problem,
                        window,
                        cx,
                    );
                    let label = keyed_input(
                        LABEL,
                        &values,
                        |v| v.key_drafts.get(LABEL).cloned().unwrap_or_default(),
                        |v, x| {
                            v.key_drafts.insert(LABEL.to_owned(), x);
                        },
                        "label (optional)",
                        window,
                        cx,
                    );
                    let pressed = values.clone();
                    let error = problem();
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            h_flex().gap_2().items_start().child(div().flex_1().child(target)).child(div().flex_1().child(label)).child(
                                Button::new("machine-add")
                                    .small()
                                    .label("Add")
                                    .on_click(move |_e, window, cx| {
                                        let (target, label) = {
                                            let v = pressed.borrow();
                                            (
                                                v.key_drafts.get(TARGET).cloned().unwrap_or_default(),
                                                v.key_drafts.get(LABEL).cloned().unwrap_or_default(),
                                            )
                                        };
                                        let result = saved::add_in(&catalog::path(), &target, &label);
                                        match result {
                                            Ok(()) => {
                                                set_problem(String::new());
                                                pressed.borrow_mut().key_drafts.remove(TARGET);
                                                pressed.borrow_mut().key_drafts.remove(LABEL);
                                                crate::backend::sync_machines();
                                                refresh_soon(cx);
                                            }
                                            Err(e) => set_problem(e),
                                        }
                                        window.refresh();
                                        cx.refresh_windows();
                                    }),
                            ),
                        )
                        .children((!error.is_empty()).then(|| error_text(error)))
                        .into_any_element()
                })),
        )
        .group(
            SettingGroup::new()
                .title("Saved machines")
                .item(SettingItem::render(|_o, _w, _cx| list().into_any_element())),
        )
}

fn list() -> impl IntoElement {
    let views = Hub::global().views();
    if views.is_empty() {
        return muted("No machines yet.").into_any_element();
    }
    div()
        .flex()
        .flex_col()
        .gap_4()
        .children(views.iter().map(row))
        .into_any_element()
}

fn row(v: &View) -> impl IntoElement + use<> {
    let id = v.machine.id.clone();
    let (reconnect_id, change_id) = (id.clone(), id);
    let enabled = v.machine.enabled;
    let summary = saved::saved(v).summary;
    let badge = v.badge();
    let mut text = div()
        .flex()
        .flex_col()
        .gap_1()
        .min_w_0()
        .child(
            h_flex()
                .gap_2()
                .child(strong(v.machine.label.clone()))
                .children((!badge.is_empty()).then(|| strong(badge))),
        )
        .child(mono(format!(
            "{}  ·  session {}",
            v.machine.target, v.machine.session
        )))
        .child(muted(v.status_text()));
    if !summary.is_empty() {
        text = text.child(muted(summary));
    }
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap_3()
        .opacity(if v.is_cached() { 0.75 } else { 1.0 })
        .child(text)
        .child(
            div()
                .flex()
                .gap_1()
                .flex_none()
                .child(
                    Button::new(SharedString::from(format!(
                        "machine-reconnect-{reconnect_id}"
                    )))
                    .outline()
                    .small()
                    .label("Reconnect")
                    .on_click(move |_e, window, cx| {
                        Hub::global().retry_now(&reconnect_id);
                        refresh_soon(cx);
                        window.refresh();
                    }),
                )
                .child(change_buttons(change_id, enabled, catalog::path())),
        )
}

/// Shows what a change left wrong. When it went through, the machines are synced and the page looks again soon.
fn settle_change(result: Result<(), String>, cx: &mut gpui_kit::App) {
    match result {
        Ok(()) => {
            set_problem(String::new());
            crate::backend::sync_machines();
            refresh_soon(cx);
        }
        Err(e) => set_problem(e),
    }
    cx.refresh_windows();
}

/// Turns a machine on or off, and removes it. Each change is made to the machines file at `file`.
fn change_buttons(id: String, enabled: bool, file: PathBuf) -> impl IntoElement {
    let (toggle_id, remove_id) = (id.clone(), id);
    let (toggle_file, remove_file) = (file.clone(), file);
    let (toggle_sel, remove_sel) = (
        format!("machine-toggle-{toggle_id}"),
        format!("machine-remove-{remove_id}"),
    );
    div()
        .flex()
        .gap_1()
        .child(
            div()
                .debug_selector(move || toggle_sel.clone())
                .child(
                    Button::new(SharedString::from(format!("machine-toggle-{toggle_id}")))
                        .outline()
                        .small()
                        .label(if enabled { "Turn off" } else { "Turn on" })
                        .on_click(move |_e, window, cx| {
                            let result = saved::set_enabled_in(&toggle_file, &toggle_id, !enabled);
                            settle_change(result, cx);
                            window.refresh();
                        }),
                ),
        )
        .child(
            div()
                .debug_selector(move || remove_sel.clone())
                .child(
                    Button::new(SharedString::from(format!("machine-remove-{remove_id}")))
                        .outline()
                        .danger()
                        .small()
                        .label("Remove")
                        .on_click(move |_e, window, cx| {
                            let result = saved::remove_in(&remove_file, &remove_id);
                            settle_change(result, cx);
                            window.refresh();
                        }),
                ),
        )
}

#[cfg(test)]
#[path = "machines_tests.rs"]
mod change_tests;
