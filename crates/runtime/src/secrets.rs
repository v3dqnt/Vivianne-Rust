//! Where credentials sit in a piece of text. One detector (R1.6): exports take them out, screens draw them masked.
//!
//! The formats follow `@deepseek-ai/dsh-client-ui-secret-mask`. Its per-format character rules are not carried over:
//! a token is a known start followed by enough characters.

use std::ops::Range;

/// Characters a masked value keeps.
const KEPT: usize = 8;
/// The shortest a token with a known start is taken for a credential.
const MIN_TOKEN: usize = 20;

/// Starts of tokens that are credentials.
const PREFIXES: [&str; 28] = [
    "sk-",
    "sk_",
    "rk_live_",
    "rk_test_",
    "whsec_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "npm_",
    "hf_",
    "xoxa-",
    "xoxb-",
    "xoxp-",
    "xoxr-",
    "xoxs-",
    "AKIA",
    "ASIA",
    "LTAI",
    "AKID",
    "AIza",
    "eyJ",
    "sbp_",
    "sb_secret_",
    "nvapi-",
];

/// Words that name a value as secret in `name=value` and `name: value`.
const NAMES: [&str; 7] = [
    "password",
    "passwd",
    "secret",
    "token",
    "api_key",
    "apikey",
    "authorization",
];

const KEY_END: &str = "PRIVATE KEY-----";

fn is_separator(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '"' | '\'' | ',' | ';' | '(' | ')' | '<' | '>' | '[' | ']' | '{' | '}' | '`'
        )
}

/// Private key blocks, whole: from the opening line past the closing one when there is one.
fn key_blocks(text: &str) -> Vec<Range<usize>> {
    let mut blocks = Vec::new();
    let mut from = 0;
    while let Some(start) = text[from..].find("-----BEGIN ").map(|i| from + i) {
        let Some(open) = text[start..]
            .find(KEY_END)
            .map(|e| start + e + KEY_END.len())
        else {
            break;
        };
        let end = text[open..]
            .find("-----END ")
            .and_then(|e| {
                let closing = open + e;
                text[closing..]
                    .find(KEY_END)
                    .map(|c| closing + c + KEY_END.len())
            })
            .unwrap_or(open);
        blocks.push(start..end);
        from = end;
    }
    blocks
}

/// The password in `scheme://user:password@host`.
fn address_password(token: &str) -> Option<Range<usize>> {
    let after = token.find("://")? + 3;
    let rest = &token[after..];
    let host = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let at = rest[..host].rfind('@')?;
    let colon = rest[..at].find(':')?;
    (colon + 1 < at).then(|| after + colon + 1..after + at)
}

/// The byte ranges of `text` that hold credentials, in order and apart.
#[must_use]
pub fn spans(text: &str) -> Vec<Range<usize>> {
    let blocks = key_blocks(text);
    let mut found = blocks.clone();
    let mut after_bearer = false;
    let mut at = 0;
    for token in text.split_inclusive(is_separator) {
        let start = at;
        at += token.len();
        let token = token.trim_end_matches(is_separator);
        if token.is_empty() {
            continue;
        }
        let inside = |range: &Range<usize>| range.start < start + token.len() && start < range.end;
        if blocks.iter().any(inside) {
            after_bearer = false;
            continue;
        }
        let known = token.len() >= MIN_TOKEN && PREFIXES.iter().any(|p| token.starts_with(p));
        let named = token.find(['=', ':']).filter(|&i| {
            i + 1 < token.len() && NAMES.iter().any(|n| token[..i].to_lowercase().contains(n))
        });
        if let Some(password) = address_password(token) {
            found.push(start + password.start..start + password.end);
        } else if after_bearer || known {
            found.push(start..start + token.len());
        } else if let Some(i) = named {
            found.push(start + i + 1..start + token.len());
        }
        after_bearer = token.eq_ignore_ascii_case("bearer");
    }
    found.sort_by_key(|r| r.start);
    found
}

/// `text` for the screen: each credential keeps its first eight characters, the rest drawn as `*`. Only what is drawn:
/// the message, its copy and what the model reads keep the original.
#[must_use]
pub fn mask(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for span in spans(text) {
        if span.start < done {
            continue;
        }
        out.push_str(&text[done..span.start]);
        for (i, c) in text[span.clone()].chars().enumerate() {
            out.push(if i < KEPT || c == '\n' { c } else { '*' });
        }
        done = span.end;
    }
    out.push_str(&text[done..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_token_keeps_eight_characters_and_the_rest_of_the_text_is_untouched() {
        let said = "use sk-abcdefghijklmnopqrstuvwx now, é";
        assert_eq!(mask(said), "use sk-abcde******************* now, é");
        assert_eq!(mask("ghp_short and sky-blue"), "ghp_short and sky-blue");
        assert_eq!(mask(""), "");
    }

    #[test]
    fn named_values_bearer_tokens_address_passwords_and_key_blocks_are_found() {
        let found = |text: &str| {
            spans(text)
                .iter()
                .map(|r| text[r.clone()].to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(found("password=hunter2 ok"), ["hunter2"]);
        assert_eq!(found("Authorization: Bearer abc123"), ["abc123"]);
        assert_eq!(
            found("see postgres://me:s3cret@db.local:5432/x"),
            ["s3cret"]
        );
        assert!(found("https://example.com:8080/a@b").is_empty());
        let block = "-----BEGIN RSA PRIVATE KEY-----\nMIIabc\n-----END RSA PRIVATE KEY-----";
        assert_eq!(found(&format!("a {block} b")), [block]);
        assert!(mask(block).starts_with("-----BEG") && !mask(block).contains("MIIabc"));
    }
}
