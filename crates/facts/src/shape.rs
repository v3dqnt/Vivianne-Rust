//! The shape of a memory write. Pure: no I/O. The model's arguments go in, and either a checked `Write` or one sentence
//! saying which rule failed and what to change comes out, so it can correct itself in one more call. Secrets are
//! checked where the fact is kept, and whether the person said it is decided by the caller.

use chrono::{Days, Months, NaiveDate};
use serde_json::Value;

use crate::facts::slots;
use crate::facts::{About, New, Source};

/// Longest `text`, in characters.
pub const MAX_TEXT: usize = 300;
/// Longest of the other fields.
const MAX_FIELD: usize = 200;
/// More sentences than this in one `text` means two facts.
const MAX_SENTENCES: usize = 2;

/// Whose memory a fact goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// The person's own, which goes with them into every project: about them, and everyone and everything they know.
    Person,
    /// This project's.
    Project,
}

/// A memory write that passed every rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    pub whose: Whose,
    pub new: New,
}

fn field(args: &Value, name: &str) -> Result<Option<String>, String> {
    let given = match &args[name] {
        Value::Number(n) => n.to_string(),
        other => other.as_str().unwrap_or_default().to_owned(),
    };
    let given = given.trim();
    if given.is_empty() {
        return Ok(None);
    }
    if given.chars().count() > MAX_FIELD || given.contains('\n') {
        return Err(format!(
            "{name} must be one line of at most {MAX_FIELD} characters."
        ));
    }
    Ok(Some(given.to_owned()))
}

/// How many sentences `text` holds: stops followed by a space and the start of another.
fn sentences(text: &str) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let breaks = chars
        .windows(3)
        .filter(|w| matches!(w[0], '.' | '!' | '?') && w[1] == ' ' && w[2].is_uppercase())
        .count();
    breaks + 1
}

/// Whether a line starts like an item of a list.
fn list_item(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("- ")
        || line.starts_with("* ")
        || line.split_once(". ").is_some_and(|(n, _)| {
            !n.is_empty() && n.len() <= 2 && n.chars().all(|c| c.is_ascii_digit())
        })
}

/// The first and last moment of a day, month or year (`YYYY-MM-DD`, `YYYY-MM`, `YYYY`), UTC, in milliseconds.
#[must_use]
pub fn when(text: &str) -> Option<(i64, i64)> {
    let parts: Vec<u32> = text
        .trim()
        .split('-')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let (first, next) = match parts[..] {
        [y] => {
            let first = NaiveDate::from_ymd_opt(i32::try_from(y).ok()?, 1, 1)?;
            (first, first.checked_add_months(Months::new(12))?)
        }
        [y, m] => {
            let first = NaiveDate::from_ymd_opt(i32::try_from(y).ok()?, m, 1)?;
            (first, first.checked_add_months(Months::new(1))?)
        }
        [y, m, d] => {
            let first = NaiveDate::from_ymd_opt(i32::try_from(y).ok()?, m, d)?;
            (first, first.checked_add_days(Days::new(1))?)
        }
        _ => return None,
    };
    if first < NaiveDate::from_ymd_opt(1900, 1, 1)? {
        return None;
    }
    let at = |day: NaiveDate| Some(day.and_hms_opt(0, 0, 0)?.and_utc().timestamp_millis());
    Some((at(first)?, at(next)? - 1))
}

fn date(args: &Value, name: &str) -> Result<Option<(i64, i64)>, String> {
    field(args, name)?
        .map(|given| {
            when(&given).ok_or_else(|| format!("{name} must be YYYY-MM-DD, YYYY-MM or YYYY."))
        })
        .transpose()
}

/// Whether the whole of `name` stands in `text`.
fn holds(text: &str, name: &str) -> bool {
    text.to_lowercase().contains(&name.to_lowercase())
}

fn is_me(name: &str) -> bool {
    ["me", "user", "the user", "i", "myself", "you"].contains(&name.to_lowercase().as_str())
}

const PETS: &[&str] = &[
    "pet", "dog", "puppy", "cat", "kitten", "bird", "parrot", "rabbit", "hamster", "fish", "horse",
    "animal",
];

/// The kind meant by a model's word for it. Models leave it out, or call a dog a person or a thing: what it is to
/// someone says more. Empty when nothing tells.
fn kind(given: &str, is: Option<&str>) -> &'static str {
    let pet = |word: &str| {
        let word = word.to_lowercase();
        word.split_whitespace()
            .last()
            .is_some_and(|w| PETS.contains(&w))
    };
    if is.is_some_and(pet) || pet(given) {
        return "pet";
    }
    match given.trim().to_lowercase().as_str() {
        "" => "",
        "person" => "person",
        "company" => "company",
        "place" => "place",
        "school" => "school",
        "project" => "project",
        "part" => "part",
        "problem" => "problem",
        _ => "thing",
    }
}

/// Checks the arguments of a `remember` call, in the order one would fix them.
///
/// # Errors
/// The rule that failed, and what to change.
pub fn parse(args: &Value) -> Result<Write, String> {
    let text = args["text"].as_str().map(str::trim).unwrap_or_default();
    if text.is_empty() {
        return Err("text is required: one fact, as a sentence.".to_owned());
    }
    let length = text.chars().count();
    if length > MAX_TEXT {
        return Err(format!(
            "text is {length} characters; the most is {MAX_TEXT}. Keep the one lasting fact."
        ));
    }
    if text.contains('\n') || list_item(text) || sentences(text) > MAX_SENTENCES {
        return Err(
            "text holds more than one fact. Save one fact per call; call again for the next."
                .to_owned(),
        );
    }
    let about = field(args, "about")?
        .ok_or("about is required: me, project, or the name of who or what it is about.")?;
    let slot = field(args, "slot")?;
    let value = field(args, "value")?;
    let known = slot.as_deref().and_then(slots::find);
    if known.is_some() && value.is_none() {
        return Err("value is required with slot: its value alone, like Acme.".to_owned());
    }
    let ties = known.is_some_and(|s| s.name == "relationship");
    let whose = if about.eq_ignore_ascii_case("project") {
        Whose::Project
    } else {
        Whose::Person
    };
    let named =
        |name: String, hint: Option<String>, kind: String| About::Named { name, kind, hint };
    let about = if whose == Whose::Project || is_me(&about) {
        if ties {
            return Err(
                "a relationship is about the other one: set about to their name, and value to what they are."
                    .to_owned(),
            );
        }
        About::Me
    } else {
        if !holds(text, &about) {
            return Err(format!(
                "text must name {about}, so it can be understood on its own."
            ));
        }
        let kind = kind(
            args["kind"].as_str().unwrap_or_default(),
            value.as_deref().filter(|_| ties),
        );
        named(about, field(args, "which")?, kind.to_owned())
    };
    let of = field(args, "of")?.filter(|name| ties && !is_me(name));
    if let Some(name) = &of
        && !holds(text, name)
    {
        return Err(format!(
            "text must name {name}, whose {} this is.",
            value.unwrap_or_default()
        ));
    }
    Ok(Write {
        whose,
        new: New {
            about,
            of: of.map(|name| named(name, None, "person".to_owned())),
            slot,
            value: value.unwrap_or_default(),
            text: text.to_owned(),
            source: Source::Inferred,
            began: date(args, "since")?.map(|(first, _)| first),
            ended: date(args, "until")?.map(|(_, last)| last),
            learned: None,
            evidence: None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn refused(args: &Value) -> String {
        parse(args).expect_err("should be refused")
    }

    #[test]
    fn a_tie_between_two_others_keeps_both_ends() {
        let write = parse(&json!({ "text": "Rahul is Priya's husband", "about": "Rahul", "slot": "relationship", "value": "husband", "of": "Priya" })).unwrap();
        assert_eq!(write.whose, Whose::Person);
        assert!(matches!(&write.new.about, About::Named { name, .. } if name == "Rahul"));
        assert!(matches!(&write.new.of, Some(About::Named { name, .. }) if name == "Priya"));
        // Never the model's to say that the person said it.
        assert_eq!(write.new.source, Source::Inferred);
    }

    #[test]
    fn each_refusal_says_what_to_change() {
        for (args, says) in [
            (json!({ "about": "me" }), "text is required"),
            (json!({ "text": "I like tea" }), "about is required"),
            (
                json!({ "text": "I work at Acme", "about": "me", "slot": "works_at" }),
                "value is required",
            ),
            (
                json!({ "text": "She moved to Delhi", "about": "Priya" }),
                "must name Priya",
            ),
            (
                json!({ "text": "Priya is my sister", "about": "me", "slot": "relationship", "value": "sister" }),
                "the other one",
            ),
            (
                json!({ "text": "I like tea", "about": "me", "since": "last May" }),
                "since must be",
            ),
            (
                json!({ "text": "Use tabs.\nUse LF.", "about": "project" }),
                "more than one fact",
            ),
            (
                json!({ "text": "1. Use tabs", "about": "project" }),
                "more than one fact",
            ),
            (
                json!({ "text": "x".repeat(MAX_TEXT + 1), "about": "me" }),
                "301",
            ),
        ] {
            assert!(refused(&args).contains(says), "{args}: {}", refused(&args));
        }
    }

    #[test]
    fn a_project_and_a_person_have_their_own_memory() {
        let project = parse(&json!({ "text": "Releases are cut from main", "about": "project", "slot": "rule", "value": "cut from main" })).unwrap();
        assert_eq!(
            (project.whose, project.new.about),
            (Whose::Project, About::Me)
        );
        assert_eq!(
            parse(&json!({ "text": "I like tea", "about": "user" }))
                .unwrap()
                .whose,
            Whose::Person
        );
    }

    #[test]
    fn a_day_a_month_and_a_year_have_a_first_and_last_moment() {
        assert_eq!(when("1970-01-01"), Some((0, 86_399_999)));
        assert_eq!(when("1970-01").unwrap().1, 31 * 86_400_000 - 1);
        assert_eq!(when("1970").unwrap().1, 365 * 86_400_000 - 1);
        for wrong in ["", "1970-13", "1970-02-30", "soon", "1970-01-01-01"] {
            assert_eq!(when(wrong), None, "{wrong}");
        }
    }
}
