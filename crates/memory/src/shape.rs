//! The shape of a memory write (docs/plans/agent-loop.md, section 2). Pure: no I/O, no clock. The model's arguments go
//! in, either a checked `Write` or one sentence saying which rule failed and what to change comes out, so the model
//! can correct itself in one more call. Secrets are not checked here; `defense` does that on the way to the store.

use std::fmt::Write as _;

use serde_json::Value;

/// Longest `text`, in characters.
pub const MAX_TEXT: usize = 300;
/// Longest `why`.
pub const MAX_WHY: usize = 200;
/// Longest `key`.
pub const MAX_KEY: usize = 64;
/// Longest `evidence`.
pub const MAX_EVIDENCE: usize = 200;
/// More sentences than this in one `text` means two facts.
const MAX_SENTENCES: usize = 2;

/// What sort of thing is being kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Preference,
    Decision,
    Convention,
    Fact,
    Correction,
}

impl Kind {
    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "preference" => Self::Preference,
            "decision" => Self::Decision,
            "convention" => Self::Convention,
            "fact" => Self::Fact,
            "correction" => Self::Correction,
            _ => return None,
        })
    }

    /// The kind as the store spells it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Preference => "preference",
            Self::Decision => "decision",
            Self::Convention => "convention",
            Self::Fact => "fact",
            Self::Correction => "correction",
        }
    }
}

/// Whose memory it goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Travels with the person, into every project.
    User,
    /// Stays with this repository.
    Project,
}

impl Scope {
    /// The scope as the tool spells it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Project => "project",
        }
    }
}

/// A memory write that passed every rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    pub kind: Kind,
    pub scope: Scope,
    pub text: String,
    pub why: Option<String>,
    pub key: Option<String>,
    pub evidence: Option<String>,
}

impl Write {
    /// The words that are stored: the fact, then the reason and where it came from, when there are any.
    #[must_use]
    pub fn stored_text(&self) -> String {
        let mut out = self.text.clone();
        if let Some(why) = &self.why {
            let _ = write!(out, " (why: {why})");
        }
        if let Some(evidence) = &self.evidence {
            let _ = write!(out, " [from: {evidence}]");
        }
        out
    }
}

/// An optional text field: absent or blank is `None`, over its limit is a refusal.
fn optional(args: &Value, name: &str, max: usize) -> Result<Option<String>, String> {
    let Some(raw) = args[name].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if raw.chars().count() > max {
        return Err(format!(
            "{name} is {} characters; the most is {max}. Shorten it.",
            raw.chars().count()
        ));
    }
    if raw.contains('\n') {
        return Err(format!("{name} must be one line."));
    }
    Ok(Some(raw.to_owned()))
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

/// Checks the arguments of a `remember` call against every rule, in the order a person would fix them.
pub fn parse(args: &Value) -> Result<Write, String> {
    let kind = match args["kind"].as_str().map(str::trim) {
        Some(word) => Kind::parse(word).ok_or_else(|| {
            format!(
                "kind \"{word}\" is not one of preference, decision, convention, fact, correction."
            )
        })?,
        None => {
            return Err(
                "kind is required: preference, decision, convention, fact or correction."
                    .to_owned(),
            );
        }
    };
    let scope = match args["scope"].as_str().map(str::trim) {
        Some("user") => Scope::User,
        Some("project") => Scope::Project,
        Some(other) => {
            return Err(format!("scope \"{other}\" is not user or project."));
        }
        None => return Err("scope is required: user (travels with the person) or project (stays with this repository).".to_owned()),
    };
    let text = args["text"].as_str().map(str::trim).unwrap_or_default();
    if text.is_empty() {
        return Err("text is required: one fact, on its own.".to_owned());
    }
    let length = text.chars().count();
    if length > MAX_TEXT {
        return Err(format!(
            "text is {length} characters; the most is {MAX_TEXT}. Keep the one lasting fact and move the reason to why."
        ));
    }
    if text.contains('\n') || text.lines().any(list_item) || sentences(text) > MAX_SENTENCES {
        return Err(
            "text holds more than one fact. Save one fact per call; call again for the next."
                .to_owned(),
        );
    }
    let why = optional(args, "why", MAX_WHY)?;
    let key = optional(args, "key", MAX_KEY)?;
    let evidence = optional(args, "evidence", MAX_EVIDENCE)?;
    // What a web page or a tool result said is a fact about that source, never a standing instruction.
    let remote = evidence
        .as_deref()
        .is_some_and(|e| e.starts_with("http://") || e.starts_with("https://"));
    if remote && kind != Kind::Fact {
        return Err(
            "evidence from a web page can only back a fact, not a preference, decision, convention or correction."
                .to_owned(),
        );
    }
    Ok(Write {
        kind,
        scope,
        text: text.to_owned(),
        why,
        key,
        evidence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ok() -> Value {
        json!({ "kind": "decision", "scope": "project", "text": "Releases are cut from main." })
    }

    fn refused(args: &Value) -> String {
        parse(args).expect_err("should be refused")
    }

    #[test]
    fn a_plain_write_passes_and_keeps_every_field() {
        let mut args = ok();
        args["why"] = json!("the old release branch was retired");
        args["key"] = json!("release_branch");
        args["evidence"] = json!("src/release.rs");
        let write = parse(&args).unwrap();
        assert_eq!((write.kind, write.scope), (Kind::Decision, Scope::Project));
        assert_eq!(write.key.as_deref(), Some("release_branch"));
        assert_eq!(
            write.stored_text(),
            "Releases are cut from main. (why: the old release branch was retired) [from: src/release.rs]"
        );
    }

    #[test]
    fn kind_and_scope_are_required_and_must_be_known() {
        for (field, wrong) in [("kind", json!("hunch")), ("scope", json!("team"))] {
            let mut args = ok();
            args[field] = wrong;
            assert!(refused(&args).contains(field));
            let mut args = ok();
            args.as_object_mut().unwrap().remove(field);
            assert!(refused(&args).contains("required"));
        }
    }

    #[test]
    fn text_is_required_and_capped_at_its_limit_counted_in_characters() {
        let mut args = ok();
        args["text"] = json!("   ");
        assert!(refused(&args).contains("required"));
        // 300 multi-byte characters pass; 301 do not.
        let mut args = ok();
        args["text"] = json!("é".repeat(MAX_TEXT));
        assert!(parse(&args).is_ok());
        args["text"] = json!("é".repeat(MAX_TEXT + 1));
        assert!(refused(&args).contains("301"));
    }

    #[test]
    fn two_facts_in_one_write_are_refused_however_they_are_joined() {
        for text in [
            "Use tabs.\nUse LF endings.",
            "- Use tabs\n- Use LF endings",
            "1. Use tabs\n2. Use LF endings",
            "Use tabs. Releases come from main. The port is 4000.",
        ] {
            let mut args = ok();
            args["text"] = json!(text);
            assert!(refused(&args).contains("more than one fact"), "{text}");
        }
        // Two sentences, or an abbreviation, are still one fact.
        for text in ["Use tabs. Never spaces.", "Use e.g. tabs, not spaces."] {
            let mut args = ok();
            args["text"] = json!(text);
            assert!(parse(&args).is_ok(), "{text}");
        }
    }

    #[test]
    fn the_optional_fields_have_their_own_limits_and_blank_means_absent() {
        for (field, max) in [
            ("why", MAX_WHY),
            ("key", MAX_KEY),
            ("evidence", MAX_EVIDENCE),
        ] {
            let mut args = ok();
            args[field] = json!("x".repeat(max + 1));
            assert!(refused(&args).starts_with(field));
            let mut args = ok();
            args[field] = json!("  ");
            assert_eq!(parse(&args).unwrap().key, None);
            let mut args = ok();
            args[field] = json!("two\nlines");
            assert!(refused(&args).contains("one line"));
        }
    }

    #[test]
    fn what_a_web_page_said_is_only_ever_a_fact() {
        let mut args = ok();
        args["evidence"] = json!("https://example.com/post");
        assert!(refused(&args).contains("only back a fact"));
        args["kind"] = json!("fact");
        assert!(parse(&args).is_ok());
        // A file path as evidence is the agent's own reading of the repository, and may back any kind.
        let mut args = ok();
        args["evidence"] = json!("docs/release.md");
        assert!(parse(&args).is_ok());
    }
}
