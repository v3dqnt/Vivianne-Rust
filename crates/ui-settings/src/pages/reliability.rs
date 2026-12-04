//! Reliability: retrying a failed request, fallback models, and the limits on a run.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::setting::{
    NumberFieldOptions, SettingField, SettingGroup, SettingItem, SettingPage,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Styled, Window, div};
use vivianne_providers::env::Selection;

use crate::saved;
use crate::values::{FallbackModel, Shared};
use crate::widgets::{btn, error_text, keyed_input, muted, note, strong};

#[cfg(test)]
#[path = "reliability_tests.rs"]
mod tests;

const ADD_FALLBACK: &str = "fallback-add";

pub fn page(values: &Shared) -> SettingPage {
    SettingPage::new("Reliability")
        .icon(IconName::Heart)
        .description("What happens when a model fails, and how far one run may go.")
        .group(retry_group(values))
        .group(fallback_group(values))
        .group(limits_group(values))
        .group(super::file_access::group(values))
}

fn retry_group(values: &Shared) -> SettingGroup {
    let (read, write) = (values.clone(), values.clone());
    SettingGroup::new()
        .item(saved::error_item(values))
        .item(
            SettingItem::new(
                "Retry temporary failures",
                SettingField::switch(
                    move |_| read.borrow().retry_transient,
                    move |on, cx| {
                        write.borrow_mut().retry_transient = on;
                        saved::save(cx, &write, move |s| {
                            vivianne_providers::env::set_auto_retry_in(s, on);
                        });
                        cx.refresh_windows();
                    },
                ),
            )
            .description("Try again, with a short wait, after a timeout or an overloaded provider."),
        )
}

fn fallback_group(values: &Shared) -> SettingGroup {
    let list = values.clone();
    let add = values.clone();
    SettingGroup::new()
        .title("Fallback models")
        .description("If the selected model keeps failing, these are tried in order.")
        .item(SettingItem::render(move |_options, _window, _cx| {
            let entries = list.borrow().fallbacks.clone();
            if entries.is_empty() {
                return muted("No fallbacks. A failing model just fails.").into_any_element();
            }
            let rows = entries.into_iter().enumerate().map(|(index, entry)| {
                let values = list.clone();
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(strong(format!("{}. {}", index + 1, entry.label())))
                    .child(
                        Button::new(("fallback-remove", index))
                            .label("Remove")
                            .ghost()
                            .small()
                            .on_click(move |_, _, cx| {
                                let remaining = {
                                    let mut v = values.borrow_mut();
                                    if index < v.fallbacks.len() {
                                        v.fallbacks.remove(index);
                                    }
                                    v.fallbacks.clone()
                                };
                                save_fallbacks(&values, &remaining, cx);
                                cx.refresh_windows();
                            }),
                    )
            });
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(rows)
                .into_any_element()
        }))
        .item(SettingItem::render(move |_options, window, cx| {
            let save_to = add.clone();
            fallback_add_row(
                &add,
                move |models, cx| save_fallbacks(&save_to, models, cx),
                window,
                cx,
            )
            .into_any_element()
        }))
        .item(saved::error_item(values))
}

/// The box and Add button for a new fallback. Add parses what is typed; a refused text stays in the box with the
/// reason under it. `save` receives the whole list after a model is added. Shared with the tests, which pass their own.
pub(super) fn fallback_add_row(
    values: &Shared,
    save: impl Fn(&[FallbackModel], &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let input = keyed_input(
        ADD_FALLBACK,
        values,
        |v| v.key_drafts.get(ADD_FALLBACK).cloned().unwrap_or_default(),
        |v, x| {
            v.key_drafts.insert(ADD_FALLBACK.to_owned(), x);
        },
        "provider/model, e.g. openai/gpt-5-nano",
        window,
        cx,
    );
    let pressed = values.clone();
    let error = values.borrow().fallback_error.clone();
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .debug_selector(|| "fallback-input".to_owned())
                        .w_full()
                        .child(input),
                )
                .child(
                    div()
                        .debug_selector(|| "fallback-add".to_owned())
                        .child(btn("fallback-add-button", "Add", move |_, _, cx| {
                            let typed = pressed
                                .borrow()
                                .key_drafts
                                .get(ADD_FALLBACK)
                                .cloned()
                                .unwrap_or_default();
                            match saved::parse_fallback(&typed) {
                                Ok(model) => {
                                    let list = {
                                        let mut v = pressed.borrow_mut();
                                        v.key_drafts.remove(ADD_FALLBACK);
                                        v.fallback_error = None;
                                        let known = v.fallbacks.iter().any(|f| f.provider == model.provider && f.id == model.id);
                                        if !known {
                                            v.fallbacks.push(model);
                                        }
                                        v.fallbacks.clone()
                                    };
                                    save(&list, cx);
                                }
                                Err(why) => pressed.borrow_mut().fallback_error = Some(why),
                            }
                            cx.refresh_windows();
                        })),
                ),
        )
        .children(error.map(error_text))
}

/// Writes the whole fallback list to `settings.json`: `fallbackModels`, with the old single entry removed.
fn save_fallbacks(values: &Shared, models: &[FallbackModel], cx: &mut App) {
    let chosen: Vec<Selection> = models
        .iter()
        .map(|m| Selection {
            provider: m.provider.clone(),
            model: m.id.clone(),
        })
        .collect();
    saved::save(cx, values, move |s| {
        vivianne_providers::env::set_fallbacks_in(s, &chosen);
    });
}

fn limits_group(values: &Shared) -> SettingGroup {
    let count = values.borrow().limits.len();
    let items = (0..count).map(|index| limit_item(values, index));
    SettingGroup::new().title("Limits").items(
        std::iter::once(note(
            "Raise these with care: more runs more of your plan and your machine.",
        ))
        .chain(items),
    )
}

fn limit_item(values: &Shared, index: usize) -> SettingItem {
    let (label, unit, min, max, default, hint) = {
        let v = values.borrow();
        let l = &v.limits[index];
        (
            l.label.clone(),
            l.unit.clone(),
            l.min,
            l.max,
            l.default,
            l.hint.clone(),
        )
    };
    let (read, write) = (values.clone(), values.clone());
    let key = values.borrow().limits[index].id.clone();
    let field = SettingField::number_input(
        NumberFieldOptions {
            min,
            max,
            step: 1.0,
        },
        move |_| read.borrow().limits[index].value,
        move |value, cx| {
            write.borrow_mut().limits[index].value = value;
            saved::save_limit(cx, &write, key.clone(), value);
            cx.refresh_windows();
        },
    )
    .default_value(default);
    let description = if hint.is_empty() {
        format!("In {unit}. Default {default}.")
    } else {
        format!("{hint} In {unit}. Default {default}.")
    };
    SettingItem::new(label, field).description(description)
}
