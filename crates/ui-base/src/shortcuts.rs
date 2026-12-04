//! Keyboard shortcuts: the one list of them, how a typed chord is read and refused, which key each row holds, and how a
//! changed key is bound in the window. What the person changed is kept in `layout_prefs`; this file says what it means.

use gpui_kit::{Action, App, KeyBinding, NoAction};

use crate::layout_prefs::{self, Layout};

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

/// One row of the table: its id, what it says, its group and the keys it starts with.
pub struct Def {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub default: &'static str,
}

pub const CATALOG: &[Def] = &[
    Def { id: "sidebar.toggle", label: "Show or hide the sidebar", group: "App", default: "Mod+B" },
    Def { id: "terminal.toggle", label: "Show or hide the terminal", group: "App", default: "Mod+J" },
    Def { id: "settings.open", label: "Open Settings", group: "App", default: "Mod+," },
    Def { id: "chat.new", label: "New chat", group: "Chat", default: "Mod+Shift+N" },
    Def { id: "chat.focus", label: "Focus the message box", group: "Chat", default: "Mod+L" },
    Def { id: "chat.stop", label: "Stop the agent", group: "Chat", default: "Mod+Shift+." },
    Def { id: "project.1", label: "Switch to project 1", group: "Projects", default: "Mod+1" },
    Def { id: "project.2", label: "Switch to project 2", group: "Projects", default: "Mod+2" },
    Def { id: "project.3", label: "Switch to project 3", group: "Projects", default: "Mod+3" },
    Def { id: "project.4", label: "Switch to project 4", group: "Projects", default: "Mod+4" },
    Def { id: "project.5", label: "Switch to project 5", group: "Projects", default: "Mod+5" },
    Def { id: "project.6", label: "Switch to project 6", group: "Projects", default: "Mod+6" },
    Def { id: "project.7", label: "Switch to project 7", group: "Projects", default: "Mod+7" },
    Def { id: "project.8", label: "Switch to project 8", group: "Projects", default: "Mod+8" },
    Def { id: "project.9", label: "Switch to project 9", group: "Projects", default: "Mod+9" },
];

/// The key `Mod` means on this system: Cmd on a Mac, Ctrl elsewhere.
#[must_use]
pub fn platform_mod() -> &'static str {
    if cfg!(target_os = "macos") { "cmd" } else { "ctrl" }
}

/// A chord the person typed, read and checked. `flags` are Mod, Ctrl, Alt and Shift, in that order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    platform_mod: &'static str,
    flags: [bool; 4],
    /// As the table shows it: `N`, `1`, `,`, `Enter`, `F5`.
    key: String,
}

const MOD_NAMES: [&str; 4] = ["Mod", "Ctrl", "Alt", "Shift"];

impl Chord {
    /// The form the table keeps and shows, for example `Mod+Shift+N`.
    #[must_use]
    pub fn canonical(&self) -> String {
        let mut parts: Vec<&str> = MOD_NAMES
            .iter()
            .zip(self.flags)
            .filter(|(_, on)| *on)
            .map(|(name, _)| *name)
            .collect();
        parts.push(&self.key);
        parts.join("+")
    }

    /// The keystroke the window binds, for example `ctrl-shift-n`.
    #[must_use]
    pub fn keystroke(&self) -> String {
        let names = [self.platform_mod, "ctrl", "alt", "shift"];
        let mut parts: Vec<String> = names
            .iter()
            .zip(self.flags)
            .filter(|(_, on)| *on)
            .map(|(name, _)| (*name).to_owned())
            .collect();
        parts.push(self.key.to_ascii_lowercase());
        parts.join("-")
    }

    fn has_plain_modifier(&self) -> bool {
        self.flags[0] || self.flags[1] || self.flags[2]
    }
}

/// Keys a text box needs for itself: a chord on them would take the typing away.
fn editing_keys(platform_mod: &str) -> Vec<String> {
    let mut keys: Vec<String> = ["a", "c", "v", "x", "z", "y"]
        .iter()
        .map(|letter| format!("{platform_mod}-{letter}"))
        .collect();
    keys.extend(["left", "right", "backspace", "delete"].iter().map(|key| format!("{platform_mod}-{key}")));
    keys
}

fn named_key(word: &str) -> Option<&'static str> {
    Some(match word.to_ascii_lowercase().as_str() {
        "enter" => "Enter",
        "escape" | "esc" => "Escape",
        "tab" => "Tab",
        "space" => "Space",
        "backspace" => "Backspace",
        "delete" => "Delete",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        _ => return None,
    })
}

/// The key as the table shows it, or `None` if this build does not bind that key.
fn key_name(word: &str) -> Option<String> {
    if let Some(name) = named_key(word) {
        return Some(name.to_owned());
    }
    if let Some(number) = word.strip_prefix(['F', 'f']).and_then(|rest| rest.parse::<u8>().ok()) {
        return (1..=12).contains(&number).then(|| format!("F{number}"));
    }
    let mut chars = word.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() => Some(c.to_ascii_uppercase().to_string()),
        (Some(c), None) if c.is_ascii_digit() || ",./;'[]`\\=".contains(c) => Some(c.to_string()),
        _ => None,
    }
}

/// Reads a chord typed as `Mod+Shift+N`, with `Mod` meaning `platform_mod`. A chord is refused, with the reason, when
/// it could take typing away, is unfinished, or is one the text boxes need.
pub fn chord(text: &str, platform_mod: &'static str) -> Result<Chord, String> {
    if text.trim().is_empty() {
        return Err("Type the keys, for example Mod+Shift+N.".to_owned());
    }
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let Some((key_word, modifier_words)) = parts.split_last() else {
        return Err("Type the keys, for example Mod+Shift+N.".to_owned());
    };
    let mut flags = [false; 4];
    for word in modifier_words {
        let slot = match word.to_ascii_lowercase().as_str() {
            "mod" => 0,
            "ctrl" => 1,
            "alt" => 2,
            "shift" => 3,
            _ => {
                return Err(format!(
                    "\u{201c}{word}\u{201d} is not a modifier. Use Mod, Ctrl, Alt or Shift, then one key."
                ));
            }
        };
        if flags[slot] {
            return Err("Use each modifier once, and Mod or Ctrl, not both.".to_owned());
        }
        flags[slot] = true;
    }
    if flags[0] && flags[1] {
        return Err("Use each modifier once, and Mod or Ctrl, not both.".to_owned());
    }
    if key_word.is_empty() {
        return Err("The keys end with a key, for example Mod+B.".to_owned());
    }
    let key = key_name(key_word)
        .ok_or_else(|| format!("\u{201c}{key_word}\u{201d} is not a key I know."))?;
    let chord = Chord { platform_mod, flags, key };
    let is_function_key = chord.key.starts_with('F');
    if !chord.has_plain_modifier() && !is_function_key {
        return Err(
            "Start with Mod, Ctrl or Alt, so typing is not taken over. Shift alone is typing.".to_owned(),
        );
    }
    if editing_keys(platform_mod).contains(&chord.keystroke()) {
        return Err(format!("{} is kept for editing text in a box.", chord.canonical()));
    }
    Ok(chord)
}

/// A row of the table with the keys it holds now: empty when it has none it can use.
pub struct Row {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub default: &'static str,
    pub keys: String,
}

fn keystroke_of(keys: &str) -> Option<String> {
    chord(keys, platform_mod()).ok().map(|c| c.keystroke())
}

/// The table as the person has left it. Rows are taken in order: a row keeps the keys it was changed to unless they
/// are unusable or another row has them, and then it falls back to its default alone.
#[must_use]
pub fn table(layout: &Layout) -> Vec<Row> {
    let mut taken: Vec<String> = Vec::new();
    CATALOG
        .iter()
        .map(|def| {
            let saved = layout.shortcuts.get(def.id).map(String::as_str);
            let usable = |keys: &str| {
                keystroke_of(keys).filter(|stroke| !taken.contains(stroke)).map(|stroke| (keys.to_owned(), stroke))
            };
            let chosen = saved
                .and_then(usable)
                .or_else(|| usable(def.default));
            let keys = match chosen {
                Some((keys, stroke)) => {
                    taken.push(stroke);
                    chord(&keys, platform_mod()).map(|c| c.canonical()).unwrap_or_default()
                }
                None => String::new(),
            };
            Row { id: def.id, label: def.label, group: def.group, default: def.default, keys }
        })
        .collect()
}

/// Changes a row's keys in `layout`. Refused, with the reason, if the keys cannot be read or another row would lose
/// the keys it has.
pub fn set_keys_in(layout: &mut Layout, id: &str, text: &str) -> Result<(), String> {
    let def = CATALOG
        .iter()
        .find(|def| def.id == id)
        .ok_or_else(|| format!("There is no shortcut called {id}."))?;
    let typed = chord(text, platform_mod())?;
    let before = table(layout);
    let mut next = layout.clone();
    if typed.canonical() == def.default {
        next.shortcuts.remove(id);
    } else {
        next.shortcuts.insert(id.to_owned(), typed.canonical());
    }
    let after = table(&next);
    let stroke = typed.keystroke();
    for (was, now) in before.iter().zip(&after) {
        let moved = was.id != id && was.keys != now.keys;
        let mine = was.id == id && now.keys != typed.canonical();
        if moved {
            return Err(format!("{} is already used by {}.", typed.canonical(), was.label));
        }
        if mine {
            let holder = after
                .iter()
                .find(|row| row.id != id && keystroke_of(&row.keys).as_deref() == Some(stroke.as_str()))
                .map_or("another shortcut", |row| row.label);
            return Err(format!("{} is already used by {holder}.", typed.canonical()));
        }
    }
    *layout = next;
    Ok(())
}

/// Changes a row's keys in the file at `path`. Nothing is written when the change is refused.
pub fn set_keys_at(path: &std::path::Path, id: &str, text: &str) -> Result<(), String> {
    let mut layout = layout_prefs::read_at(path);
    set_keys_in(&mut layout, id, text)?;
    layout_prefs::write_at(path, &layout)
}

/// Brings a row back to its default in the file at `path`.
pub fn reset_at(path: &std::path::Path, id: &str) -> Result<(), String> {
    let mut layout = layout_prefs::read_at(path);
    layout.shortcuts.remove(id);
    layout_prefs::write_at(path, &layout)
}

/// Changes a row's keys in the app's layout, uses them and saves them.
pub fn set_keys(id: &str, text: &str) -> Result<(), String> {
    let mut layout = layout_prefs::get();
    set_keys_in(&mut layout, id, text)?;
    layout_prefs::store(layout)
}

/// Brings a row back to its default in the app's layout and saves it.
pub fn reset(id: &str) -> Result<(), String> {
    let mut layout = layout_prefs::get();
    layout.shortcuts.remove(id);
    layout_prefs::store(layout)
}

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
