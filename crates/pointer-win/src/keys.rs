//! Chords and text as Windows wants them: virtual-key codes in press order, and UTF-16 units to type.

/// Virtual-key codes for a chord (as `vivianne_pointer::chord` normalises them), modifiers first. `None` if a part is
/// not a key we know.
#[must_use]
pub fn chord(chord: &str) -> Option<Vec<u16>> {
    chord.split('+').map(key).collect()
}

fn key(name: &str) -> Option<u16> {
    Some(match name {
        "ctrl" | "primary" => 0x11,
        "shift" => 0x10,
        "alt" => 0x12,
        "meta" => 0x5B,
        "enter" => 0x0D,
        "tab" => 0x09,
        "escape" => 0x1B,
        "space" => 0x20,
        "backspace" => 0x08,
        "delete" => 0x2E,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "," => 0xBC,
        "." => 0xBE,
        "/" => 0xBF,
        "=" => 0xBB,
        "-" => 0xBD,
        "[" => 0xDB,
        "]" => 0xDD,
        function
            if function
                .strip_prefix('f')
                .and_then(|n| n.parse::<u16>().ok())
                .is_some_and(|n| (1..=12).contains(&n)) =>
        {
            0x6F + function[1..].parse::<u16>().ok()?
        }
        other => {
            let mut chars = other.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                return None;
            };
            // Letters and digits share their ASCII code with their virtual key (letters in upper case).
            if c.is_ascii_digit() || c.is_ascii_lowercase() {
                u16::from(c.to_ascii_uppercase() as u8)
            } else {
                return None;
            }
        }
    })
}

/// What to send to type `text`: one UTF-16 unit at a time, so any character types without a keyboard layout.
#[must_use]
pub fn units(text: &str) -> Vec<u16> {
    text.replace("\r\n", "\n")
        .replace('\n', "\r")
        .encode_utf16()
        .collect()
}

/// `RegisterHotKey` modifier bits.
pub const ALT: u32 = 0x1;
pub const CONTROL: u32 = 0x2;
pub const SHIFT: u32 = 0x4;
pub const WIN: u32 = 0x8;

/// A global shortcut as Windows wants it: modifier bits and one virtual key. At least one modifier is required, so a
/// bare letter can never be taken from every other program.
#[must_use]
pub fn hotkey(chord: &str) -> Option<(u32, u16)> {
    let lower = chord.to_lowercase();
    let mut parts: Vec<&str> = lower.split('+').map(str::trim).collect();
    let main = parts.pop()?;
    let mut mods = 0;
    for part in parts {
        mods |= match part {
            "ctrl" | "control" | "mod" | "primary" => CONTROL,
            "alt" | "option" => ALT,
            "shift" => SHIFT,
            "win" | "meta" | "super" => WIN,
            _ => return None,
        };
    }
    if mods == 0
        || matches!(
            main,
            "ctrl"
                | "control"
                | "mod"
                | "primary"
                | "alt"
                | "option"
                | "shift"
                | "win"
                | "meta"
                | "super"
        )
    {
        return None;
    }
    key(main).map(|vk| (mods, vk))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_come_first_in_the_order_written() {
        assert_eq!(chord("ctrl+shift+a"), Some(vec![0x11, 0x10, 0x41]));
        assert_eq!(
            chord("primary+c"),
            Some(vec![0x11, 0x43]),
            "primary is ctrl on Windows"
        );
        assert_eq!(chord("meta+r"), Some(vec![0x5B, 0x52]));
        assert_eq!(chord("alt+tab"), Some(vec![0x12, 0x09]));
    }

    #[test]
    fn named_keys_and_punctuation() {
        for (name, code) in [
            ("enter", 0x0D),
            ("tab", 0x09),
            ("escape", 0x1B),
            ("space", 0x20),
            ("backspace", 0x08),
            ("delete", 0x2E),
            ("home", 0x24),
            ("end", 0x23),
            ("pageup", 0x21),
            ("pagedown", 0x22),
            ("left", 0x25),
            ("up", 0x26),
            ("right", 0x27),
            ("down", 0x28),
            ("0", 0x30),
            ("9", 0x39),
            ("z", 0x5A),
            (",", 0xBC),
            (".", 0xBE),
            ("/", 0xBF),
            ("=", 0xBB),
            ("-", 0xBD),
            ("[", 0xDB),
            ("]", 0xDD),
        ] {
            assert_eq!(chord(name), Some(vec![code]), "{name}");
        }
    }

    #[test]
    fn unknown_keys_are_refused() {
        assert_eq!(chord("ctrl+hello"), None);
        assert_eq!(chord(""), None);
        assert_eq!(chord("ctrl+"), None);
    }

    #[test]
    fn text_is_utf16_so_emoji_are_two_units() {
        assert_eq!(units("hi"), vec![0x68, 0x69]);
        assert_eq!(units("é"), vec![0xE9]);
        assert_eq!(units("😀"), vec![0xD83D, 0xDE00]);
        assert_eq!(
            units("a\nb"),
            vec![0x61, 0x0D, 0x62],
            "a line break types as Enter"
        );
        assert!(units("").is_empty());
    }

    #[test]
    fn a_global_shortcut_is_modifiers_plus_one_key() {
        assert_eq!(hotkey("Control+Space"), Some((CONTROL, 0x20)));
        assert_eq!(hotkey("ctrl+alt+space"), Some((CONTROL | ALT, 0x20)));
        assert_eq!(hotkey("Alt+K"), Some((ALT, 0x4B)));
        assert_eq!(hotkey("Shift+Win+Enter"), Some((SHIFT | WIN, 0x0D)));
        assert_eq!(
            hotkey("Mod+Space"),
            Some((CONTROL, 0x20)),
            "Mod is Control on Windows"
        );
    }

    #[test]
    fn a_bare_key_or_a_nonsense_chord_is_refused() {
        for bad in [
            "Space",
            "k",
            "",
            "Ctrl+",
            "Ctrl+Hello",
            "Ctrl+Alt",
            "Ctrl+Space+K",
        ] {
            assert_eq!(hotkey(bad), None, "{bad}");
        }
    }

    #[test]
    fn function_keys_f1_to_f12() {
        assert_eq!(chord("f1"), Some(vec![0x70]));
        assert_eq!(chord("f12"), Some(vec![0x7B]));
        assert_eq!(chord("f13"), None);
        assert_eq!(hotkey("Ctrl+Alt+F11"), Some((CONTROL | ALT, 0x7A)));
    }
}
