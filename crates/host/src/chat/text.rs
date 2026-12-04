//! Small ways of saying things, the same in every interface.

const TITLE_MAX_CHARS: usize = 28;

/// A thread's title as any list shows it: a credential in it masked, then cut to one short line. Open threads and
/// saved ones both go through this, so neither can show a pasted key (B1).
#[must_use]
pub fn saved_title(text: &str) -> String {
    shorten(&vivianne_runtime::secrets::mask(text), TITLE_MAX_CHARS)
}

/// Cut `text` to `max` characters on one line, adding an ellipsis when shortened.
#[must_use]
pub fn shorten(text: &str, max: usize) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= max {
        return one_line;
    }
    let cut: String = one_line.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_title_is_masked_and_capped_like_an_open_one() {
        let key = "sk-abcdefghij1234567890abcd";
        let shown = saved_title(&format!("why does {key} fail"));
        assert!(!shown.contains(key), "{shown}");
        assert!(saved_title(&"word ".repeat(40)).chars().count() <= TITLE_MAX_CHARS + 1);
    }

    #[test]
    fn short_text_is_kept_whole() {
        assert_eq!(shorten("fix the bug", 28), "fix the bug");
    }

    #[test]
    fn newlines_collapse_to_one_line() {
        assert_eq!(shorten("fix\n  the\nbug", 28), "fix the bug");
    }

    #[test]
    fn long_text_is_cut_with_an_ellipsis_on_characters_not_bytes() {
        assert_eq!(shorten("ééééé ééééé", 7), "ééééé é…");
    }
}
