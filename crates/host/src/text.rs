//! Small words and shapes every screen says the same way: "1 file" and "2 files", the letter in an avatar, the
//! "N more" under a list that was cut. Pure, so each is tested here once instead of being copied into each crate.

use unicode_segmentation::UnicodeSegmentation as _;

/// `1 file`, `2 files`.
#[must_use]
pub fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// "812 B", "12 KB", "3.4 MB".
#[must_use]
pub fn bytes(n: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    match n {
        0..KB => format!("{n} B"),
        KB..MB => format!("{} KB", n / KB),
        _ => format!("{}.{} MB", n / MB, (n % MB) * 10 / MB),
    }
}

/// The first user-perceived character of `text` (an emoji with its modifiers, a letter with its accent), upper-cased
/// when it is a letter. `?` when there is nothing to show.
#[must_use]
pub fn initial(text: &str) -> String {
    text.trim()
        .graphemes(true)
        .next()
        .map_or_else(|| "?".to_owned(), str::to_uppercase)
}

/// The initials of a name's first two words: "Ada Lovelace" is `AL`, "ada" is `A`, "" is `?`.
#[must_use]
pub fn initials(name: &str) -> String {
    let letters: String = name.split_whitespace().take(2).map(initial).collect();
    if letters.is_empty() {
        "?".to_owned()
    } else {
        letters
    }
}

/// `N more` for what a list left out, `None` when it showed everything.
#[must_use]
pub fn more(total: usize, shown: usize) -> Option<String> {
    (total > shown).then(|| format!("{} more", total - shown))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_is_singular() {
        assert_eq!(plural(1, "file", "files"), "1 file");
        assert_eq!(plural(0, "file", "files"), "0 files");
        assert_eq!(plural(2, "entry", "entries"), "2 entries");
    }

    #[test]
    fn sizes_are_said_in_the_unit_that_fits() {
        assert_eq!(bytes(1), "1 B");
        assert_eq!(bytes(1_048_576), "1.0 MB");
        assert_eq!(bytes(3 * 1024 * 1024 + 512 * 1024), "3.5 MB");
    }

    #[test]
    fn an_initial_is_one_whole_character() {
        assert_eq!(initial("ada"), "A");
        assert_eq!(initial("  élodie"), "É");
        // A family emoji is seven code points and one character.
        assert_eq!(
            initial("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} Smith"),
            "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"
        );
        // A letter and its combining accent stay together.
        assert_eq!(initial("e\u{301}tienne"), "E\u{301}");
        assert_eq!(initial(""), "?");
        assert_eq!(initial("   "), "?");
    }

    #[test]
    fn initials_take_the_first_two_words() {
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("ada"), "A");
        assert_eq!(initials("Ada King Lovelace"), "AK");
        assert_eq!(initials(""), "?");
    }

    #[test]
    fn a_cut_list_says_how_many_it_left_out() {
        assert_eq!(more(5, 5), None);
        assert_eq!(more(3, 5), None);
        assert_eq!(more(60, 12).as_deref(), Some("48 more"));
    }
}
