//! Keyboard shortcuts in a window: their actions, and binding the keys each row holds. The list and its rules are the
//! host's.

use gpui_kit::{Action, App, KeyBinding, NoAction};

use crate::layout_prefs::Layout;
pub use vivianne_host::saved::shortcuts::{
    CATALOG, Chord, Def, Row, chord, keystroke_of, platform_mod, reset, reset_at, set_keys, set_keys_at, set_keys_in, table,
};

gpui_kit::actions!(
    vivianne,
    [
        ToggleSidebar,
        ToggleTerminal,
        OpenSettings,
        NewChat,
        FocusMessage,
        StopAgent,
        SwitchProject1,
        SwitchProject2,
        SwitchProject3,
        SwitchProject4,
        SwitchProject5,
        SwitchProject6,
        SwitchProject7,
        SwitchProject8,
        SwitchProject9,
    ]
);

fn action_for(id: &str) -> Option<Box<dyn Action>> {
    Some(match id {
        "sidebar.toggle" => Box::new(ToggleSidebar),
        "terminal.toggle" => Box::new(ToggleTerminal),
        "settings.open" => Box::new(OpenSettings),
        "chat.new" => Box::new(NewChat),
        "chat.focus" => Box::new(FocusMessage),
        "chat.stop" => Box::new(StopAgent),
        "project.1" => Box::new(SwitchProject1),
        "project.2" => Box::new(SwitchProject2),
        "project.3" => Box::new(SwitchProject3),
        "project.4" => Box::new(SwitchProject4),
        "project.5" => Box::new(SwitchProject5),
        "project.6" => Box::new(SwitchProject6),
        "project.7" => Box::new(SwitchProject7),
        "project.8" => Box::new(SwitchProject8),
        "project.9" => Box::new(SwitchProject9),
        _ => return None,
    })
}

/// Binds the table as `after` has it. The keys `before` held stop firing first, so a changed key is off at once and
/// the rest of the keymap (the text boxes' keys included) is left as it was.
pub fn bind(cx: &mut App, before: &Layout, after: &Layout) {
    let retired = table(before).into_iter().filter_map(|row| keystroke_of(&row.keys)).map(|keys| {
        (keys, Box::new(NoAction {}) as Box<dyn Action>)
    });
    let live = table(after).into_iter().filter_map(|row| {
        let keys = keystroke_of(&row.keys)?;
        Some((keys, action_for(row.id)?))
    });
    let bindings: Vec<KeyBinding> = retired
        .chain(live)
        .filter_map(|(keys, action)| KeyBinding::load(&keys, action, None, false, None, cx).ok())
        .collect();
    cx.bind_keys(bindings);
}

#[cfg(test)]
#[path = "shortcuts_tests.rs"]
mod tests;
