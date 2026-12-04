//! Appearance: theme, interface size, how the chat looks, and the companion robot.

use gpui_kit::component::IconName;
use gpui_kit::component::setting::{
    NumberFieldOptions, SettingField, SettingGroup, SettingItem, SettingPage,
};
use gpui_kit::{App, SharedString};
use vivianne_ui_base::appearance::{self, Appearance};

use crate::theme;
use crate::values::{Shared, Values};
use crate::widgets::{field_dropdown, field_number, field_switch};

const MODES: [(&str, &str); 3] = [
    ("dark", "Dark"),
    ("light", "Light"),
    ("system", "Match the system"),
];
const DENSITIES: [(&str, &str); 2] = [("comfortable", "Comfortable"), ("compact", "Compact")];
const WIDTHS: [(&str, &str); 3] = [("narrow", "Narrow"), ("normal", "Normal"), ("wide", "Wide")];
const VISUALS: [(&str, &str); 3] = [
    ("helps", "When it helps"),
    ("always", "Always"),
    ("never", "Never"),
];
const ROBOT_MOVES: [(&str, &str); 3] = [
    ("busy", "While the agent works"),
    ("always", "Always"),
    ("never", "Never"),
];
const FACES: [(&str, &str); 4] = [
    ("0", "Round"),
    ("1", "Square"),
    ("2", "Sleepy"),
    ("3", "Spark"),
];

const SCALE: NumberFieldOptions = NumberFieldOptions {
    min: 0.8,
    max: 1.4,
    step: 0.05,
};
const ROBOT_SCALE: NumberFieldOptions = NumberFieldOptions {
    min: 0.5,
    max: 2.0,
    step: 0.1,
};

pub fn page(values: &Shared) -> SettingPage {
    SettingPage::new("Appearance")
        .icon(IconName::Palette)
        .description("How Vivianne looks and reads.")
        .group(theme_group(values))
        .group(chat_group(values))
        .group(robot_group(values))
}

/// Puts what is chosen into what the page edits.
pub fn show(v: &mut Values, look: Appearance) {
    let words = serde_json::to_value(look).unwrap_or_default();
    let word = |key: &str| words[key].as_str().unwrap_or_default().to_owned();
    v.mode = word("mode");
    v.chat_density = word("density");
    v.chat_width = word("width");
    v.visuals = word("visuals");
    v.scale = look.scale();
}

/// What the page says is chosen.
fn chosen(v: &Values) -> Appearance {
    serde_json::from_value(serde_json::json!({
        "mode": v.mode, "scale": v.scale, "density": v.chat_density, "width": v.chat_width, "visuals": v.visuals,
    }))
    .unwrap_or_default()
}

/// Keeps the page's choice and redraws the app with it.
fn commit(values: &Shared, cx: &mut App) {
    let look = chosen(&values.borrow());
    appearance::set(look);
    theme::apply(cx);
    cx.refresh_windows();
}

/// A dropdown whose choice takes effect at once.
fn look_dropdown(
    values: &Shared,
    options: &[(&'static str, &'static str)],
    get: fn(&Values) -> String,
    set: fn(&mut Values, String),
) -> SettingField<SharedString> {
    let options = options
        .iter()
        .map(|(value, label)| (SharedString::from(*value), SharedString::from(*label)))
        .collect();
    let (read, write) = (values.clone(), values.clone());
    SettingField::dropdown(
        options,
        move |_| SharedString::from(get(&read.borrow())),
        move |value, cx| {
            set(&mut write.borrow_mut(), value.to_string());
            commit(&write, cx);
        },
    )
}

// The control keeps it between 0.8 and 1.4.
#[allow(clippy::cast_possible_truncation)]
fn size_field(values: &Shared) -> SettingField<f64> {
    let (read, write) = (values.clone(), values.clone());
    SettingField::number_input(
        SCALE,
        // Two places: the stored size is a shorter float than the control counts in.
        move |_| (f64::from(read.borrow().scale) * 100.0).round() / 100.0,
        move |value, cx| {
            write.borrow_mut().scale = value as f32;
            commit(&write, cx);
        },
    )
}

fn theme_group(values: &Shared) -> SettingGroup {
    SettingGroup::new().title("Theme").items([
        SettingItem::new(
            "Mode",
            look_dropdown(values, &MODES, |v| v.mode.clone(), |v, x| v.mode = x),
        )
        .description("Dark, light, or whatever your system is set to."),
        SettingItem::new("Interface size", size_field(values))
            .description("Makes text and standard controls larger or smaller. 1.0 is the default."),
    ])
}

fn chat_group(values: &Shared) -> SettingGroup {
    SettingGroup::new().title("Chat").items([
        SettingItem::new(
            "Density",
            look_dropdown(
                values,
                &DENSITIES,
                |v| v.chat_density.clone(),
                |v, x| v.chat_density = x,
            ),
        )
        .description("How much room there is between messages."),
        SettingItem::new(
            "Width",
            look_dropdown(
                values,
                &WIDTHS,
                |v| v.chat_width.clone(),
                |v, x| v.chat_width = x,
            ),
        )
        .description("How wide the conversation column is."),
        SettingItem::new(
            "Visual replies",
            look_dropdown(
                values,
                &VISUALS,
                |v| v.visuals.clone(),
                |v, x| v.visuals = x,
            ),
        )
        .description("Charts drawn in the chat instead of described in words."),
        SettingItem::new(
            "Read replies aloud",
            field_switch(values, |v| v.read_aloud, |v, on| v.read_aloud = on),
        )
        .description("Speak each reply when it finishes."),
    ])
}

fn robot_group(values: &Shared) -> SettingGroup {
    SettingGroup::new().title("Companion").items([
        SettingItem::new(
            "Size",
            field_number(
                values,
                ROBOT_SCALE,
                |v| f64::from(v.robot_scale),
                |v, x| v.robot_scale = x as f32,
            ),
        ),
        SettingItem::new(
            "Moves",
            field_dropdown(
                values,
                &ROBOT_MOVES,
                |v| v.robot_move.clone(),
                |v, x| v.robot_move = x,
            ),
        ),
        SettingItem::new(
            "Face",
            field_dropdown(
                values,
                &FACES,
                |v| v.face.to_string(),
                |v, x| v.face = x.parse().unwrap_or(0),
            ),
        ),
    ])
}

#[cfg(test)]
#[path = "appearance_tests.rs"]
mod tests;
