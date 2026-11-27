//! Credentials drawn masked on screen. Port of `ui-secret-mask`: a value is recognised by its published format alone
//! (provider key and token starts, JSON Web Tokens, private key blocks, the password of an address), so passwords in
//! prose and `name=value` pairs stay as written. Exports take out more than this (`crate::export::redact`), and use
//! these formats too.

use std::ops::Range;

/// Characters of a prefixed key left readable: the provider's start and little else.
const VISIBLE_PREFIX: usize = 8;

#[derive(Clone, Copy)]
enum Shape {
    /// At least `min` characters of the class.
    Run,
    /// `min` to this many, and no letter or digit after.
    Bounded(usize),
    /// At least `min`, with a digit among them (hyphenated names rarely have one).
    Sk,
    /// Exactly `min`.
    Google,
    /// Three runs joined by `.eyJ` and `.`.
    Jwt,
}

type Class = fn(u8) -> bool;

fn key(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn alnum_dash(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-'
}

fn upper_alnum(b: u8) -> bool {
    b.is_ascii_uppercase() || b.is_ascii_digit()
}

/// What each token starts with, the characters that follow, and how many.
const FORMATS: [(&str, Class, Shape, usize); 26] = [
    ("sk-", key, Shape::Sk, 20),
    ("AIza", key, Shape::Google, 35),
    ("ghp_", alnum, Shape::Run, 36),
    ("gho_", alnum, Shape::Run, 36),
    ("ghu_", alnum, Shape::Run, 36),
    ("ghs_", alnum, Shape::Run, 36),
    ("ghr_", alnum, Shape::Run, 36),
    ("github_pat_", word, Shape::Run, 22),
    ("glpat-", key, Shape::Run, 20),
    ("npm_", alnum, Shape::Run, 36),
    ("hf_", alnum, Shape::Run, 30),
    ("AKIA", upper_alnum, Shape::Bounded(16), 16),
    ("ASIA", upper_alnum, Shape::Bounded(16), 16),
    ("LTAI", alnum, Shape::Bounded(20), 12),
    ("AKID", alnum, Shape::Bounded(36), 28),
    ("xoxa-", alnum_dash, Shape::Run, 10),
    ("xoxb-", alnum_dash, Shape::Run, 10),
    ("xoxp-", alnum_dash, Shape::Run, 10),
    ("xoxr-", alnum_dash, Shape::Run, 10),
    ("xoxs-", alnum_dash, Shape::Run, 10),
    ("sk_live_", alnum, Shape::Run, 16),
    ("sk_test_", alnum, Shape::Run, 16),
    ("rk_live_", alnum, Shape::Run, 16),
    ("rk_test_", alnum, Shape::Run, 16),
    ("whsec_", alnum, Shape::Run, 24),
    ("eyJ", key, Shape::Jwt, 8),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    KeyBlock,
    Address,
    Prefixed,
}

fn run_end(bytes: &[u8], from: usize, class: Class) -> usize {
    from + bytes
        .get(from..)
        .map_or(0, |rest| rest.iter().take_while(|&&b| class(b)).count())
}

/// The end of the prefixed token starting at `at`.
fn token_end(bytes: &[u8], at: usize) -> Option<usize> {
    if at > 0 && word(bytes[at - 1]) {
        return None;
    }
    let rest = &bytes[at..];
    let &(literal, class, shape, min) =
        FORMATS.iter().find(|f| rest.starts_with(f.0.as_bytes()))?;
    let start = at + literal.len();
    let end = run_end(bytes, start, class);
    let length = end - start;
    if length < min {
        return None;
    }
    match shape {
        Shape::Run => Some(end),
        Shape::Google => Some(start + min),
        Shape::Sk => bytes[start..end]
            .iter()
            .any(u8::is_ascii_digit)
            .then_some(end),
        Shape::Bounded(max) => {
            (length <= max && !bytes.get(end).is_some_and(|&b| word(b))).then_some(end)
        }
        Shape::Jwt => {
            if !bytes[end..].starts_with(b".eyJ") {
                return None;
            }
            let payload = end + 4;
            let dot = run_end(bytes, payload, key);
            if dot - payload < min || bytes.get(dot) != Some(&b'.') {
                return None;
            }
            let signature = run_end(bytes, dot + 1, key);
            (signature - dot > min).then_some(signature)
        }
    }
}

/// The end of `PRIVATE KEY-----` after a label starting at `from`.
fn label_end(bytes: &[u8], from: usize) -> Option<usize> {
    const TAIL: &[u8] = b"PRIVATE KEY";
    let label = run_end(bytes, from, |b| upper_alnum(b) || b == b' ');
    let tail = label
        .checked_sub(TAIL.len())
        .filter(|&t| t >= from && label - from <= 51)?;
    bytes[tail..]
        .starts_with(b"PRIVATE KEY-----")
        .then_some(tail + TAIL.len() + 5)
}

/// The end of the private key block starting at `at`: after its `END` line, or the end of the text.
fn block_end(text: &str, at: usize) -> Option<usize> {
    let header = label_end(text.as_bytes(), at + "-----BEGIN ".len())?;
    let closing = text[header..]
        .match_indices("-----END ")
        .find_map(|(line, found)| label_end(text.as_bytes(), header + line + found.len()));
    Some(closing.unwrap_or(text.len()))
}

/// The password in `scheme://user:password@`, for the `://` at `at`.
fn address_password(bytes: &[u8], at: usize) -> Option<Range<usize>> {
    let scheme = bytes[..at]
        .iter()
        .rev()
        .take_while(|&&b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'+' | b'.' | b'-')
        })
        .count();
    if !(2..=16).contains(&scheme) || !bytes[at - scheme].is_ascii_lowercase() {
        return None;
    }
    let user = at + 3;
    let colon = run_end(bytes, user, |b| {
        !(b.is_ascii_whitespace() || matches!(b, b'/' | b':' | b'@' | b'?' | b'#'))
    });
    if colon - user > 256 || bytes.get(colon) != Some(&b':') {
        return None;
    }
    let end = run_end(bytes, colon + 1, |b| {
        !(b.is_ascii_whitespace() || matches!(b, b'/' | b'@' | b'?' | b'#'))
    });
    (end > colon + 1 && bytes.get(end) == Some(&b'@')).then_some(colon + 1..end)
}

/// Credentials in start order. Overlapping ones join the earliest and take its form, so none is drawn half masked.
fn found(text: &str) -> Vec<(Range<usize>, Kind)> {
    let bytes = text.as_bytes();
    let mut all = Vec::new();
    for at in 0..bytes.len() {
        if bytes[at..].starts_with(b"-----BEGIN ") {
            all.extend(block_end(text, at).map(|end| (at..end, Kind::KeyBlock)));
        } else if bytes[at..].starts_with(b"://") {
            all.extend(address_password(bytes, at).map(|r| (r, Kind::Address)));
        } else if let Some(end) = token_end(bytes, at) {
            all.push((at..end, Kind::Prefixed));
        }
    }
    all.sort_by_key(|(r, _)| r.start);
    let mut joined: Vec<(Range<usize>, Kind)> = Vec::new();
    for (range, kind) in all {
        match joined.last_mut() {
            Some((last, _)) if range.start < last.end => last.end = last.end.max(range.end),
            _ => joined.push((range, kind)),
        }
    }
    joined
}

/// The byte ranges of `text` that hold credentials, in order and apart.
#[must_use]
pub fn spans(text: &str) -> Vec<Range<usize>> {
    found(text).into_iter().map(|(range, _)| range).collect()
}

fn stars(out: &mut String, hidden: &str) {
    out.extend(
        hidden
            .chars()
            .map(|c| if matches!(c, '\n' | '\r') { c } else { '*' }),
    );
}

/// `text` for the screen. A key keeps its first eight characters, an address password none, a key block its `BEGIN`
/// and `END` lines. Only what is drawn: the message, its copy and what the model reads keep the original.
#[must_use]
pub fn mask(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (range, kind) in found(text) {
        out.push_str(&text[done..range.start]);
        let secret = &text[range.clone()];
        match kind {
            Kind::Prefixed => {
                let kept = secret
                    .char_indices()
                    .nth(VISIBLE_PREFIX)
                    .map_or(secret.len(), |(i, _)| i);
                out.push_str(&secret[..kept]);
                stars(&mut out, &secret[kept..]);
            }
            Kind::Address => stars(&mut out, secret),
            Kind::KeyBlock => {
                let body = secret.find('\n').map_or(0, |i| i + 1);
                let closing = secret
                    .rfind("\n-----END")
                    .filter(|&i| i >= body)
                    .unwrap_or(secret.len());
                out.push_str(&secret[..body]);
                stars(&mut out, &secret[body..closing]);
                out.push_str(&secret[closing..]);
            }
        }
        done = range.end;
    }
    out.push_str(&text[done..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SK: &str = "sk-abcdefghij1234567890abcd";

    #[test]
    fn a_key_keeps_eight_characters_wherever_it_sits() {
        let hidden = format!("sk-abcde{}", "*".repeat(SK.len() - 8));
        for around in [
            "use {} now é",
            "OPENAI_KEY={}",
            "--key={}",
            "https://x.test/a?key={}&b=1",
            "\"{}\"",
        ] {
            assert_eq!(
                mask(&around.replace("{}", SK)),
                around.replace("{}", &hidden)
            );
        }
        let google = format!("AIza{}", "a1".repeat(18));
        assert!(mask(&format!("?key={google}")).starts_with("?key=AIzaa1a1****"));
        let jwt = "eyJhbGciOiJI.eyJzdWIiOiIx.SflKxwRJSMeK";
        assert!(mask(jwt).starts_with("eyJhbGci****"));
    }

    #[test]
    fn names_and_words_that_only_look_like_a_start_stay_as_written() {
        for plain in [
            "npm_config_cache=/usr/local/some/where/long",
            "desk-reservation-service-v2-config-map",
            "the task-0123456789012345678901 id",
            "sk-hyphenated-names-have-no-digits",
            "ASIAPACIFICREGIONNAMES and hf_model_name_here",
            "password=hunter2 and Authorization: Bearer abc",
            "https://example.com:8080/a@b",
            "",
        ] {
            assert_eq!(mask(plain), plain);
        }
    }

    #[test]
    fn an_address_password_is_hidden_whole_and_a_key_block_keeps_its_lines() {
        assert_eq!(
            mask("see postgres://me:s3cret@db.local/x"),
            "see postgres://me:******@db.local/x"
        );
        let block = "-----BEGIN RSA PRIVATE KEY-----\nMIIabc\nde\n-----END RSA PRIVATE KEY-----";
        assert_eq!(
            mask(&format!("a {block} b")),
            "a -----BEGIN RSA PRIVATE KEY-----\n******\n**\n-----END RSA PRIVATE KEY----- b"
        );
        let open = "-----BEGIN PRIVATE KEY-----\nMIIabc";
        assert_eq!(mask(open), "-----BEGIN PRIVATE KEY-----\n******");
        assert!(
            !mask("-----BEGIN PRIVATE KEY----- MIIabc -----END PRIVATE KEY-----")
                .contains("MIIabc")
        );
    }
}
