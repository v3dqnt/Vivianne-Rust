//! Keys that must not reach the model: a result that holds the shape of a private key or of a well-known service's
//! token has it replaced before the model, the conversation and the copy kept aside for a long result see it. Only shapes that cannot be
//! anything else are hidden; a password in a config file has no shape and is not found by this.

use std::sync::OnceLock;

use std::borrow::Cow;

use regex::{Regex, RegexSet};

/// What a hidden secret is replaced with. `write` and `edit` refuse text that holds it, so a file the model rewrote
/// from a masked reading cannot end up with the marker where the key was.
pub const MARKER: &str = "[secret hidden]";

const SHAPES: [&str; 8] = [
    r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----",
    // A block cut short by a limit or a quote has no end line.
    r"-----BEGIN [A-Z ]*PRIVATE KEY-----[A-Za-z0-9+/=\s]{40,}",
    r"\bAKIA[0-9A-Z]{16}\b",
    r"\bgh[pousr]_[A-Za-z0-9]{36,}\b",
    r"\bgithub_pat_[A-Za-z0-9_]{50,}\b",
    r"\bsk-(?:ant-|proj-)?[A-Za-z0-9_-]{32,}\b",
    r"\bxox[baprs]-[A-Za-z0-9-]{20,}\b",
    r"\bAIza[0-9A-Za-z_-]{35}\b",
];

/// All the shapes as one set, to ask once whether any matches, and each alone, to replace it.
#[allow(clippy::expect_used)] // literal patterns, every one exercised by the tests
fn compiled() -> &'static (RegexSet, Vec<Regex>) {
    static COMPILED: OnceLock<(RegexSet, Vec<Regex>)> = OnceLock::new();
    COMPILED.get_or_init(|| {
        (
            RegexSet::new(SHAPES).expect("the secret shapes are valid"),
            SHAPES
                .iter()
                .map(|shape| Regex::new(shape).expect("a secret shape is valid"))
                .collect(),
        )
    })
}

/// `text` with every secret shape replaced, and how many were. Text with none is returned as it is, uncopied.
#[must_use]
pub fn mask(text: &str) -> (Cow<'_, str>, usize) {
    let (set, shapes) = compiled();
    let matching = set.matches(text);
    if !matching.matched_any() {
        return (Cow::Borrowed(text), 0);
    }
    let mut out = text.to_owned();
    let mut hidden = 0;
    for i in &matching {
        let found = shapes[i].find_iter(&out).count();
        if found > 0 {
            hidden += found;
            out = shapes[i].replace_all(&out, MARKER).into_owned();
        }
    }
    (Cow::Owned(out), hidden)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Built apart, so this file holds no key-shaped string for a scanner to find.
    fn key(prefix: &str, body_len: usize) -> String {
        format!(
            "{prefix}{}",
            "a1B2"
                .repeat(body_len)
                .chars()
                .take(body_len)
                .collect::<String>()
        )
    }

    #[test]
    fn the_shapes_of_keys_are_hidden_and_ordinary_text_is_not() {
        let pem = format!(
            "-----BEGIN RSA PRIVATE KEY-----\n{}\n-----END RSA PRIVATE KEY-----",
            "MIIEow".repeat(20)
        );
        let cases = [
            pem,
            key("AKIA", 16).to_uppercase(),
            key("ghp_", 40),
            key("sk-", 40),
            key("sk-ant-", 40),
            key("xoxb-", 30),
            key("AIza", 35),
        ];
        for case in cases {
            let text = format!("before {case} after");
            let (out, hidden) = mask(&text);
            assert!(hidden >= 1 && out.contains(MARKER), "{out}");
            assert!(!out.contains(&case[case.len() - 12..]), "{out}");
        }
        for plain in [
            "task-force and sk-learn",
            "ghost_town",
            "AKIA short",
            "a password = hunter2",
            "use sk- as a prefix",
        ] {
            let (out, hidden) = mask(plain);
            assert_eq!((&*out, hidden), (plain, 0), "{plain}");
        }
    }

    #[test]
    fn a_block_with_no_end_line_is_hidden_too() {
        let cut = format!("-----BEGIN PRIVATE KEY-----\n{}", "MIIEvg".repeat(30));
        let (out, hidden) = mask(&cut);
        assert_eq!(hidden, 1);
        assert!(!out.contains("MIIEvg"));
    }
}
