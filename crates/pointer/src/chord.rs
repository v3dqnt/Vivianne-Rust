//! Key chords: `ctrl+shift+a`, `enter`, `primary+c`. People and models spell keys many ways; everything is mapped to
//! one spelling, and anything that is not a plain chord is refused.

/// The canonical chord for `value`, or `None` if it is not one.
#[must_use]
pub fn normalize(value: &str) -> Option<String> {
    let lowered = value.to_lowercase();
    let spaced = lowered.split_whitespace().collect::<Vec<_>>().join(" ");
    let parts: Vec<String> = spaced
        .split('+')
        .map(|part| alias(part.trim()).to_owned())
        .collect();
    let (key, modifiers) = parts.split_last()?;
    let plain_key = key.chars().count() == 1
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ",./=[]-".contains(c))
        || NAMED.contains(&key.as_str());
    (plain_key && modifiers.len() <= 4 && modifiers.iter().all(|m| MODIFIERS.contains(&m.as_str())))
        .then(|| parts.join("+"))
}

const MODIFIERS: [&str; 5] = ["primary", "ctrl", "alt", "shift", "meta"];
const NAMED: [&str; 14] = [
    "space",
    "enter",
    "tab",
    "escape",
    "backspace",
    "delete",
    "home",
    "end",
    "left",
    "right",
    "up",
    "down",
    "pageup",
    "pagedown",
];

/// Names models and people use for the same key.
fn alias(part: &str) -> &str {
    match part {
        "control" | "ctl" => "ctrl",
        "cmd" | "command" => "primary",
        "win" | "windows" | "super" | "os" | "gui" => "meta",
        "option" | "opt" => "alt",
        "return" | "cr" => "enter",
        "esc" => "escape",
        "del" => "delete",
        "bs" => "backspace",
        "spacebar" | "space bar" => "space",
        "arrowup" | "arrow_up" | "arrow up" => "up",
        "arrowdown" | "arrow_down" | "arrow down" => "down",
        "arrowleft" | "arrow_left" | "arrow left" => "left",
        "arrowright" | "arrow_right" | "arrow right" => "right",
        "pgup" | "page_up" | "page up" | "prior" => "pageup",
        "pgdn" | "page_down" | "page down" | "next" => "pagedown",
        "equal" | "equals" => "=",
        "minus" | "dash" | "hyphen" => "-",
        "comma" => ",",
        "period" | "dot" => ".",
        "slash" | "forwardslash" => "/",
        "bracketleft" | "leftbracket" => "[",
        "bracketright" | "rightbracket" => "]",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings_are_mapped_to_one_chord() {
        assert_eq!(
            normalize("Control + Shift + A").as_deref(),
            Some("ctrl+shift+a")
        );
        assert_eq!(normalize("cmd+c").as_deref(), Some("primary+c"));
        assert_eq!(normalize("Return").as_deref(), Some("enter"));
        assert_eq!(normalize("page down").as_deref(), Some("pagedown"));
        assert_eq!(normalize("win+arrow left").as_deref(), Some("meta+left"));
        assert_eq!(normalize("ctrl+comma").as_deref(), Some("ctrl+,"));
        assert_eq!(normalize("  Esc ").as_deref(), Some("escape"));
    }

    #[test]
    fn four_modifiers_and_a_key_is_the_most() {
        assert_eq!(
            normalize("primary+ctrl+alt+shift+a").as_deref(),
            Some("primary+ctrl+alt+shift+a")
        );
        assert_eq!(normalize("primary+ctrl+alt+shift+meta+a"), None);
    }

    #[test]
    fn empty_parts_and_stray_keys_are_refused_not_dropped() {
        for bad in [
            "+delete",
            "ctrl++a",
            "ctrl+enter+",
            "a+b",
            "ctrl+",
            "",
            "ctrl+f13",
            "hello",
            "ctrl+shift",
        ] {
            assert_eq!(normalize(bad), None, "{bad}");
        }
    }
}
