//! Automations: prompts that run by themselves, on a schedule or when a file appears in a folder. They are made by
//! asking the agent ("every weekday at nine, summarise what changed in the repo"); this page shows them and switches
//! them on and off.

use std::rc::Rc;

use chrono::{DateTime, Local};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage};
use gpui_kit::prelude::*;
use gpui_kit::{SharedString, Styled, div};
use vivianne_runtime::automation::{self, Automation};

use super::tasks::TasksView;
use crate::values::Shared;
use crate::widgets::{confirm, error_text, mono, muted, strong};

/// What the Turn on/off and Delete buttons do. They are passed in, so a test can give fake ones and see what is asked.
pub(super) struct Actions {
    pub set_enabled: Rc<dyn Fn(&str, bool) -> Result<(), String>>,
    pub delete: Rc<dyn Fn(&str) -> Result<(), String>>,
}

fn actions() -> Actions {
    Actions {
        set_enabled: Rc::new(|id, on| automation::set_enabled(id, on).map(|_| ())),
        delete: Rc::new(|id| automation::delete(id).map(|_| ())),
    }
}

/// Why the last Turn on/off or Delete of an automation failed, kept in the drafts under its id.
fn problem_key(id: &str) -> String {
    format!("automation-error-{id}")
}

pub fn page(values: &Shared) -> SettingPage {
    let values = values.clone();
    SettingPage::new("Automations")
        .icon(IconName::Calendar)
        .description("Prompts that run on their own. Ask the agent to make one, for example: \"every weekday at 9, summarise what changed in this repo\".")
        .group(
            SettingGroup::new().title("Scheduled").item(SettingItem::render(move |_options, _window, _cx| {
                let items = automation::list();
                if items.is_empty() {
                    return muted("No automations yet.").into_any_element();
                }
                let (values, actions) = (values.clone(), actions());
                v_flex()
                    .gap_4()
                    .children(items.iter().map(|a| row(a, &values, &actions)))
                    .into_any_element()
            })),
        )
        .group(
            SettingGroup::new()
                .title("Tasks")
                .description("Messages delivered to a conversation at a time, while the app is open.")
                .item(SettingItem::render(|_options, window, cx| {
                    window.use_keyed_state("tasks-view", cx, TasksView::new)
                })),
        )
}

/// An epoch time as the user's own clock reads it.
fn when(ms: Option<u64>) -> String {
    ms.and_then(|ms| DateTime::from_timestamp_millis(i64::try_from(ms).ok()?))
        .map_or_else(
            || "never".to_owned(),
            |t| {
                t.with_timezone(&Local)
                    .format("%a %d %b, %H:%M")
                    .to_string()
            },
        )
}

/// Keeps what a change said: nothing when it worked, else the reason, shown under the automation.
fn note(values: &Shared, id: &str, result: Result<(), String>) {
    let mut v = values.borrow_mut();
    match result {
        Ok(()) => {
            v.key_drafts.remove(&problem_key(id));
        }
        Err(why) => {
            v.key_drafts.insert(problem_key(id), why);
        }
    }
}

fn row(a: &Automation, values: &Shared, actions: &Actions) -> impl IntoElement + use<> {
    let trigger = a.folder.as_ref().map_or_else(
        || {
            format!(
                "cron {} · next {}",
                a.cron,
                if a.enabled {
                    when(a.next_run)
                } else {
                    "off".to_owned()
                }
            )
        },
        |folder| {
            format!(
                "when a file is new in {folder}{}",
                a.glob
                    .as_ref()
                    .map(|g| format!(" ({g})"))
                    .unwrap_or_default()
            )
        },
    );
    let problem = values
        .borrow()
        .key_drafts
        .get(&problem_key(&a.id))
        .cloned()
        .filter(|why| !why.is_empty());
    let enabled = a.enabled;
    let (id, toggle, delete) = (a.id.clone(), actions.set_enabled.clone(), actions.delete.clone());
    let (toggle_values, delete_values) = (values.clone(), values.clone());
    let (toggle_id, delete_id) = (id.clone(), id.clone());
    let row = h_flex()
        .items_start()
        .justify_between()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .min_w_0()
                .child(strong(a.name.clone()))
                .child(mono(trigger))
                .child(muted(a.prompt.clone()))
                .child(muted(format!("last run {}", when(a.last_run)))),
        )
        .child(
            h_flex()
                .gap_1()
                .flex_none()
                .child(
                    div()
                        .debug_selector(|| "automation-toggle".to_owned())
                        .child(
                            Button::new(SharedString::from(format!("automation-toggle-{}", a.id)))
                                .outline()
                                .small()
                                .label(if enabled { "Turn off" } else { "Turn on" })
                                .on_click(move |_event, window, cx| {
                                    let result = toggle(&toggle_id, !enabled);
                                    note(&toggle_values, &toggle_id, result);
                                    window.refresh();
                                    cx.refresh_windows();
                                }),
                        ),
                )
                .child(
                    div()
                        .debug_selector(|| "automation-delete".to_owned())
                        .child(
                            Button::new(SharedString::from(format!("automation-delete-{}", a.id)))
                                .outline()
                                .danger()
                                .small()
                                .label("Delete")
                                .on_click(move |_event, window, cx| {
                                    let (values, delete, id) = (delete_values.clone(), delete.clone(), delete_id.clone());
                                    confirm(
                                        window,
                                        cx,
                                        "Delete this automation?",
                                        "It is removed and will not run again. Its past runs stay in the conversations they made.",
                                        "Delete",
                                        true,
                                        move |window, cx| {
                                            let result = delete(&id);
                                            note(&values, &id, result);
                                            window.refresh();
                                            cx.refresh_windows();
                                        },
                                    );
                                }),
                        ),
                ),
        );
    v_flex()
        .gap_1()
        .child(row)
        .children(problem.map(|why| {
            div()
                .debug_selector(|| "automation-error".to_owned())
                .child(error_text(why))
        }))
        .debug_selector(move || format!("automation-row-{id}"))
}

#[cfg(test)]
#[path = "automations_tests.rs"]
mod tests;
