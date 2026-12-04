//! Layout & shortcuts: which side the sidebar sits on, and every keyboard shortcut. A key is checked when it is set: a
//! refused one keeps the key it had, and the reason is shown under its row. What is kept is `vivianne_ui_base`'s.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, SharedString, Window, div, px};
use vivianne_ui_base::layout_prefs::{self, Side};
use vivianne_ui_base::shortcuts;

use crate::values::{Shared, Values};
use crate::widgets::{error_text, keyed_input_with, note, typed_or};

const SIDES: [(&str, &str); 2] = [("left", "Left"), ("right", "Right")];
/// The row the sidebar's side reports its refusals under, beside the shortcut ids.
const SIDE_ROW: &str = "sidebar.side";

/// Where a changed key goes: the app's saved layout, or a stand-in in tests. Each says why it was refused, if so.
#[derive(Clone)]
pub struct Store {
    pub set: Rc<dyn Fn(&str, &str, &mut App) -> Result<(), String>>,
    pub reset: Rc<dyn Fn(&str, &mut App) -> Result<(), String>>,
}

/// The app's store: a key is checked, saved, and bound in the windows as soon as it changes.
fn app_store() -> Store {
    Store {
        set: Rc::new(|id, text, cx| {
            let before = layout_prefs::get();
            shortcuts::set_keys(id, text)?;
            shortcuts::bind(cx, &before, &layout_prefs::get());
            cx.refresh_windows();
            Ok(())
        }),
        reset: Rc::new(|id, cx| {
            let before = layout_prefs::get();
            shortcuts::reset(id)?;
            shortcuts::bind(cx, &before, &layout_prefs::get());
            cx.refresh_windows();
            Ok(())
        }),
    }
}

pub fn page(values: &Shared) -> SettingPage {
    let mut page = SettingPage::new("Layout & shortcuts")
        .icon(IconName::Frame)
        .description("Where things sit, and the keys that drive them.")
        .group(
            SettingGroup::new()
                .title("Layout")
                .item(SettingItem::new("Sidebar", side_field(values))),
        );
    for group in shortcut_groups(values, &app_store()) {
        page = page.group(group);
    }
    page
}

fn side_field(values: &Shared) -> SettingField<SharedString> {
    let options = SIDES
        .iter()
        .map(|(value, label)| (SharedString::from(*value), SharedString::from(*label)))
        .collect();
    let (read, write) = (values.clone(), values.clone());
    SettingField::dropdown(
        options,
        move |_| SharedString::from(read.borrow().sidebar_side.clone()),
        move |word, cx| choose_side(&write, &word, cx),
    )
    .default_value(SharedString::from("left"))
}

/// Keeps the side the person picked and moves the sidebar to it at once.
fn choose_side(values: &Shared, word: &str, cx: &mut App) {
    let Some(side) = Side::parse(word) else {
        return;
    };
    let mut layout = layout_prefs::get();
    layout.sidebar_side = side;
    let outcome = layout_prefs::store(layout);
    settle(&mut values.borrow_mut(), SIDE_ROW, SIDE_ROW, outcome);
    values.borrow_mut().sidebar_side = word.to_owned();
    cx.refresh_windows();
}

/// One group per kind of shortcut, in the order they first appear.
fn shortcut_groups(values: &Shared, store: &Store) -> Vec<SettingGroup> {
    let rows: Vec<(String, String)> = values
        .borrow()
        .shortcuts
        .iter()
        .map(|s| (s.group.clone(), s.id.clone()))
        .collect();
    let mut order: Vec<String> = Vec::new();
    for (group, _) in &rows {
        if !order.contains(group) {
            order.push(group.clone());
        }
    }
    order
        .into_iter()
        .map(|group| {
            let items: Vec<SettingItem> = rows
                .iter()
                .filter(|(g, _)| *g == group)
                .map(|(_, id)| shortcut_item(values, store, id.clone()))
                .collect();
            let hint = (group == "Chat").then(|| {
                note("Type keys as Mod+Shift+N. Mod is Ctrl on Windows and Linux, Cmd on a Mac.")
            });
            SettingGroup::new().title(group).items(hint.into_iter().chain(items))
        })
        .collect()
}

fn shortcut_item(values: &Shared, store: &Store, id: String) -> SettingItem {
    let (values, store) = (values.clone(), store.clone());
    SettingItem::render(move |_options, window, cx| shortcut_row(&values, &id, &store, window, cx))
}

/// A row: its name, the box with its keys, Set and Reset, and the reason a key was refused.
pub fn shortcut_row(
    values: &Shared,
    id: &str,
    store: &Store,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (label, keys) = values
        .borrow()
        .shortcuts
        .iter()
        .find(|s| s.id == id)
        .map(|s| (s.label.clone(), s.keys.clone()))
        .unwrap_or_default();
    let draft = format!("shortcut:{id}");
    let shown = typed_or(values, &draft, &keys);
    let typed_key = draft.clone();
    let input = keyed_input_with(
        draft.clone(),
        values,
        shown,
        move |v, text| {
            v.key_drafts.insert(typed_key.clone(), text);
        },
        "Mod+Shift+N",
        window,
        cx,
    );

    let (set_values, set_store, set_id, set_draft, set_keys) =
        (values.clone(), store.clone(), id.to_owned(), draft.clone(), keys.clone());
    let set = Button::new(format!("shortcut-set-{id}"))
        .outline()
        .small()
        .label("Set")
        .on_click(move |_event, window, cx| {
            let text = typed_or(&set_values, &set_draft, &set_keys);
            let outcome = (set_store.set)(&set_id, &text, cx);
            settle(&mut set_values.borrow_mut(), &set_id, &set_draft, outcome);
            refresh_keys(&set_values);
            window.refresh();
            cx.refresh_windows();
        });

    let (reset_values, reset_store, reset_id, reset_draft) =
        (values.clone(), store.clone(), id.to_owned(), draft.clone());
    let reset = Button::new(format!("shortcut-reset-{id}"))
        .outline()
        .small()
        .label("Reset")
        .on_click(move |_event, window, cx| {
            let outcome = (reset_store.reset)(&reset_id, cx);
            settle(&mut reset_values.borrow_mut(), &reset_id, &reset_draft, outcome);
            refresh_keys(&reset_values);
            window.refresh();
            cx.refresh_windows();
        });

    let input_selector = format!("shortcut-input-{id}");
    let (set_selector, reset_selector) =
        (format!("shortcut-set-{id}"), format!("shortcut-reset-{id}"));
    let error_selector = format!("shortcut-error-{id}");
    let error = values.borrow().shortcut_error.get(id).cloned();
    let refusal =
        error.map(|why| div().debug_selector(move || error_selector.clone()).child(error_text(why)));
    v_flex()
        .w_full()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .child(div().w(px(200.0)).min_w_0().truncate().child(label))
                .child(
                    div()
                        .debug_selector(move || input_selector.clone())
                        .w(px(200.0))
                        .child(input),
                )
                .child(div().debug_selector(move || set_selector.clone()).child(set))
                .child(div().debug_selector(move || reset_selector.clone()).child(reset)),
        )
        .children(refusal)
        .into_any_element()
}

/// Settles a change: a refusal is kept as the row's reason; a change that was made clears the reason and the typing.
fn settle(v: &mut Values, row: &str, draft: &str, outcome: Result<(), String>) {
    match outcome {
        Ok(()) => {
            v.shortcut_error.remove(row);
            v.key_drafts.remove(draft);
        }
        Err(why) => {
            v.shortcut_error.insert(row.to_owned(), why);
        }
    }
}

/// Reads every row's keys again from the app's layout, so the boxes show what is now bound.
fn refresh_keys(values: &Shared) {
    let rows = shortcuts::table(&layout_prefs::get());
    let mut v = values.borrow_mut();
    for shortcut in &mut v.shortcuts {
        if let Some(row) = rows.iter().find(|row| row.id == shortcut.id) {
            shortcut.keys = row.keys.clone();
        }
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
