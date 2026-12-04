//! Components: the optional pieces Vivianne can install, and what each is for.

use gpui_kit::base::h_flex;
use gpui_kit::component::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage};
use gpui_kit::prelude::*;
use gpui_kit::{Styled, div};

use crate::values::{ComponentEntry, Shared};
use crate::widgets::{muted, pill, strong};

pub fn page(values: &Shared) -> SettingPage {
    SettingPage::new("Components")
        .icon(IconName::Inbox)
        .description("Optional pieces that add abilities. Install only what you use.")
        .group(SettingGroup::new().item(list(values)))
}

fn list(values: &Shared) -> SettingItem {
    let values = values.clone();
    SettingItem::render(move |_options, _window, _cx| {
        let entries = values.borrow().components.clone();
        let rows = entries
            .into_iter()
            .enumerate()
            .map(|(index, entry)| row(&values, index, &entry));
        div()
            .flex()
            .flex_col()
            .gap_4()
            .children(rows)
            .into_any_element()
    })
}

fn row(values: &Shared, index: usize, entry: &ComponentEntry) -> impl IntoElement + use<> {
    let toggle = values.clone();
    let (id, installed) = (entry.id.clone(), entry.installed);
    let label = if entry.installed { "Remove" } else { "Install" };
    let button = Button::new(("component", index))
        .label(label)
        .small()
        .on_click(move |_, _, cx| {
            toggle
                .borrow_mut()
                .key_drafts
                .insert(note_key(&id), press_message(installed).to_owned());
            cx.refresh_windows();
        });
    let message = values
        .borrow()
        .key_drafts
        .get(&note_key(&entry.id))
        .cloned();
    let sel = format!("component-action-{index}");
    h_flex()
        .justify_between()
        .items_center()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(strong(entry.name.clone()))
                        .child(pill(entry.size.clone())),
                )
                .child(muted(entry.desc.clone()))
                .children(entry.note.clone().map(muted))
                .children(message.map(muted)),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .children(entry.installed.then(|| pill("Installed")))
                .child(div().debug_selector(move || sel.clone()).child(button)),
        )
}

/// Where a component's last answer is kept in the drafts.
fn note_key(id: &str) -> String {
    format!("component-msg-{id}")
}

/// What pressing a component's button says: installing and removing are not built yet, so neither changes anything.
fn press_message(installed: bool) -> &'static str {
    if installed {
        "Removing from this page is not available yet."
    } else {
        "Installing from this page is not available yet."
    }
}

#[cfg(test)]
#[path = "components_tests.rs"]
mod click_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_press_says_its_own_words() {
        assert_eq!(
            press_message(false),
            "Installing from this page is not available yet."
        );
        assert_eq!(
            press_message(true),
            "Removing from this page is not available yet."
        );
    }
}
