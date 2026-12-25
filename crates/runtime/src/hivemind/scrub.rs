//! Takes personal details and secrets out of text before it is used for anything else. Patterns, with a checksum
//! where there is one (a card number that fails the Luhn sum is just a number, and is left alone).
//!
//! Names of people cannot be found by pattern. They are removed where they sit in a known place (a git author line, a
//! home folder), and a person's own name written in prose is not caught; the export says so.

use std::sync::LazyLock;

use regex::{Captures, Regex};

#[allow(clippy::expect_used)]
fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static PRIVATE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|\z)")
});
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(?:sk|pk|rk|xox[abprs])[-_][A-Za-z0-9_-]{16,}|\bgh[pousr]_[A-Za-z0-9]{20,}|\bAKIA[0-9A-Z]{16}\b|\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{6,}|(?i:bearer)\s+[A-Za-z0-9._~+/=-]{16,}",
    )
});
static ASSIGNED: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"(?i)\b([A-Za-z0-9_-]*(?:api[_-]?key|secret|token|passwd|password|pwd|auth)[A-Za-z0-9_-]*)(\s*[:=]\s*)(["']?)([^\s"',;]{6,})"#,
    )
});
static LONG_TOKEN: LazyLock<Regex> = LazyLock::new(|| re(r"\b[A-Za-z0-9+/_-]{36,}={0,2}"));
static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| re(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}"));
static IBAN: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){2,7}(?: ?[A-Z0-9]{1,3})?\b"));
static CARD: LazyLock<Regex> = LazyLock::new(|| re(r"\b\d(?:[ -]?\d){12,18}\b"));
static SSN: LazyLock<Regex> = LazyLock::new(|| re(r"\b\d{3}-\d{2}-\d{4}\b"));
static PHONE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?:\+\d{1,3}[ .-]?)?(?:\(\d{2,4}\)[ .-]?|\d{2,4}[ .-])\d{3,4}[ .-]\d{3,4}\b")
});
static IPV4: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)\b"));
static IPV6: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\b(?:[0-9a-f]{1,4}:){5,7}[0-9a-f]{1,4}\b"));
static HOME: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?i)((?:[A-Za-z]:)?[\\/]+(?:Users|home)[\\/]+)[^\\/\s"'<>:*?|]+"#));
static GIT_PERSON: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?mi)^(\s*(?:author|committer|from|co-authored-by|signed-off-by|reviewed-by):\s*)(.+)$")
});
static GIT_CONFIG: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)(user\.(?:name|email)\s*[= ]\s*)(.+)"));
static URL_CREDENTIALS: LazyLock<Regex> = LazyLock::new(|| re(r"(://)[^/\s:@]+:[^/\s@]+@"));
static URL_SECRET_PARAM: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)([?&](?:token|access_token|key|apikey|api_key|sig|signature|password|code)=)([^&\s]+)")
});

/// What was removed, in total.
pub type Found = usize;

fn luhn(digits: &str) -> bool {
    let nums: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    if !(13..=19).contains(&nums.len()) {
        return false;
    }
    let sum: u32 = nums
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| {
            if i % 2 == 1 {
                let x = d * 2;
                if x > 9 { x - 9 } else { x }
            } else {
                *d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

fn iban_ok(text: &str) -> bool {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if !(15..=34).contains(&compact.len()) {
        return false;
    }
    let moved = format!("{}{}", &compact[4..], &compact[..4]);
    let mut rest = 0_u32;
    for c in moved.chars() {
        let value = match c {
            '0'..='9' => c.to_digit(10).unwrap_or(0),
            'A'..='Z' => c as u32 - 'A' as u32 + 10,
            _ => return false,
        };
        rest = if value > 9 {
            (rest * 100 + value) % 97
        } else {
            (rest * 10 + value) % 97
        };
    }
    rest == 1
}

fn replace(
    text: &mut String,
    pattern: &Regex,
    found: &mut Found,
    with: impl Fn(&Captures) -> Option<String>,
) {
    let mut count = 0;
    let out = pattern
        .replace_all(text, |caps: &Captures| match with(caps) {
            Some(new) => {
                count += 1;
                new
            }
            None => caps[0].to_owned(),
        })
        .into_owned();
    *found += count;
    *text = out;
}

/// Whether a value is already one of this scrubber's own markers, so a second pass changes nothing.
fn placeholder(value: &str) -> bool {
    let v = value.trim();
    v.starts_with('<') && v.ends_with('>') && !v[1..v.len() - 1].contains(['<', '>', ' '])
}

fn mixed(token: &str) -> bool {
    token.chars().any(|c| c.is_ascii_digit()) && token.chars().any(|c| c.is_ascii_alphabetic())
}

/// `text` with everything personal or secret replaced by a placeholder such as `<email>`, and how many replacements
/// were made. `project` is the project folder's path, replaced by `<project>` wherever it appears.
#[must_use]
#[allow(clippy::single_char_pattern)]
pub fn scrub(text: &str, project: &str) -> (String, Found) {
    let mut found = 0;
    let mut t = text.to_owned();
    for root in [
        project.to_owned(),
        project.replace('\\', "/"),
        project.replace('/', "\\"),
    ] {
        if root.len() > 3 && t.contains(&root) {
            t = t.replace(&root, "<project>");
        }
    }
    replace(&mut t, &PRIVATE_KEY, &mut found, |_| {
        Some("<private-key>".to_owned())
    });
    replace(&mut t, &TOKEN, &mut found, |_| Some("<secret>".to_owned()));
    replace(&mut t, &ASSIGNED, &mut found, |c| {
        (!placeholder(&c[4])).then(|| format!("{}{}{}<secret>", &c[1], &c[2], &c[3]))
    });
    replace(&mut t, &URL_CREDENTIALS, &mut found, |c| {
        Some(format!("{}<credentials>@", &c[1]))
    });
    replace(&mut t, &URL_SECRET_PARAM, &mut found, |c| {
        (!placeholder(&c[2])).then(|| format!("{}<secret>", &c[1]))
    });
    replace(&mut t, &GIT_PERSON, &mut found, |c| {
        (!placeholder(&c[2])).then(|| format!("{}<person>", &c[1]))
    });
    replace(&mut t, &GIT_CONFIG, &mut found, |c| {
        (!placeholder(&c[2])).then(|| format!("{}<person>", &c[1]))
    });
    replace(&mut t, &EMAIL, &mut found, |_| Some("<email>".to_owned()));
    replace(&mut t, &IBAN, &mut found, |c| {
        iban_ok(&c[0]).then(|| "<iban>".to_owned())
    });
    replace(&mut t, &CARD, &mut found, |c| {
        luhn(&c[0]).then(|| "<card>".to_owned())
    });
    replace(&mut t, &SSN, &mut found, |_| Some("<id-number>".to_owned()));
    replace(&mut t, &PHONE, &mut found, |c| {
        let groups: Vec<&str> = c[0]
            .split(|ch: char| !ch.is_ascii_digit())
            .filter(|g| !g.is_empty())
            .collect();
        let card_like = groups.len() >= 3 && groups.iter().all(|g| g.len() == 4);
        (c[0].chars().filter(char::is_ascii_digit).count() >= 8 && !card_like)
            .then(|| "<phone>".to_owned())
    });
    replace(&mut t, &IPV4, &mut found, |c| {
        (!matches!(&c[0], "127.0.0.1" | "0.0.0.0") && !c[0].starts_with("255."))
            .then(|| "<ip>".to_owned())
    });
    replace(&mut t, &IPV6, &mut found, |_| Some("<ip>".to_owned()));
    replace(&mut t, &HOME, &mut found, |c| {
        (!c[0].ends_with("<user>")).then(|| format!("{}<user>", &c[1]))
    });
    replace(&mut t, &LONG_TOKEN, &mut found, |c| {
        (mixed(&c[0]) && !c[0].contains("<")).then(|| "<secret>".to_owned())
    });
    (t, found)
}

/// Whether `text` still holds something [`scrub`] would take out: the second look, after a model has handled it.
#[must_use]
pub fn leaks(text: &str, project: &str) -> bool {
    scrub(text, project).1 > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One of every kind, made up for the test.
    const FIXTURE: &str = "\
Email jane.doe@example.com or call +1 415-555-0132 (also (212) 555 0199).\n\
Card 4111 1111 1111 1111 and IBAN GB82 WEST 1234 5698 7654 32 plus SSN 123-45-6789.\n\
Key sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUV, token ghp_abcdefghijklmnopqrstuvwxyz0123, AKIAABCDEFGHIJKLMNOP.\n\
api_key = \"s3cr3t-value-12345\" and Authorization: Bearer abcdefghijklmnopqrstuvwxyz012345.\n\
JWT eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefghijk\n\
Server 203.0.113.42 and 2001:0db8:85a3:0000:0000:8a2e:0370:7334.\n\
File C:\\Users\\jane\\work\\app\\main.rs and /home/jane/code and /Users/jane/x.\n\
Author: Jane Doe <jane.doe@example.com>\n\
git config user.name Jane Doe\n\
Clone https://jane:hunter2@git.example.com/r.git?token=abc123def456 now.\n\
-----BEGIN RSA PRIVATE KEY-----\nMIIEpAIBAAKCAQEA\n-----END RSA PRIVATE KEY-----\n\
Project at C:\\Users\\jane\\work\\app\\src.";

    #[test]
    fn every_kind_of_private_detail_is_taken_out() {
        let (clean, found) = scrub(FIXTURE, "C:\\Users\\jane\\work\\app");
        for gone in [
            "jane.doe",
            "415-555-0132",
            "555 0199",
            "4111 1111",
            "GB82",
            "123-45-6789",
            "sk-ant-api03",
            "ghp_abc",
            "AKIAABCDEFGHIJKLMNOP",
            "s3cr3t-value",
            "abcdefghijklmnopqrstuvwxyz012345",
            "eyJhbGci",
            "203.0.113.42",
            "2001:0db8",
            "jane",
            "hunter2",
            "abc123def456",
            "MIIEpAIB",
            "Jane Doe",
        ] {
            assert!(!clean.contains(gone), "{gone} is still there:\n{clean}");
        }
        assert!(found >= 15, "{found}");
        assert!(clean.contains("<project>"), "{clean}");
        assert!(
            !leaks(&clean, "C:\\Users\\jane\\work\\app"),
            "a second look finds more:\n{clean}"
        );
    }

    #[test]
    fn ordinary_text_numbers_and_code_are_left_alone() {
        for fine in [
            "Version 1.2.3 of the crate, built in 4567 ms with 12 workers.",
            "The order number is 1234 5678 9012 3456 but that is not a card.",
            "let id = uuid::Uuid::new_v4(); // 127.0.0.1 and 0.0.0.0 are loopback",
            "See src/pages/login.rs line 40, e.g. for the router.",
            "const MAX: usize = 4096; fn main() { println!(\"hi\"); }",
        ] {
            let (clean, found) = scrub(fine, "");
            assert_eq!((clean.as_str(), found), (fine, 0), "{fine}");
        }
    }

    #[test]
    fn the_sums_decide_a_card_and_an_iban() {
        assert!(luhn("4111111111111111") && !luhn("4111111111111112"));
        assert!(iban_ok("GB82 WEST 1234 5698 7654 32") && !iban_ok("GB82 WEST 1234 5698 7654 33"));
    }
}
