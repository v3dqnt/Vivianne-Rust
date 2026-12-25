//! The memory tools (`remember`, `recall`, `answer`, `forget`) over one memory, what goes beside a request, and what is
//! kept after it. Everything here gives the words a model reads, so they are the same wherever the memory is.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::facts::{About, Answer, Ask, Gap, Hit, Kept, Memory, NewNote, Note, Source};
use crate::facts::{ids, when};
use crate::shape::{self, Whose, Write as Checked};
use crate::words;

/// Most facts and notes one recall gives.
pub const HITS: usize = 6;
pub const NOTES: usize = 3;
pub const NOTE_CHARS: usize = 400;
/// Most the standing facts may take, in characters.
pub const STANDING: usize = 1_200;
/// How much of memory rides in with a request.
const CONTEXT_HITS: usize = 3;
const CONTEXT_NOTES: usize = 2;
const CONTEXT_CHARS: usize = 300;
/// How much of a note has to be in the conversation already for it not to be brought in again.
const ECHO_CHARS: usize = 200;
/// The fewest characters of an id that name one memory.
pub const SHORTEST_ID: usize = 6;
/// Most facts taken from one reading of the notes.
const LEARNED: usize = 20;

type Sql<T> = rusqlite::Result<T>;

/// What the person did lately, which is what makes a fact theirs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Heard {
    /// What they typed or said, oldest first.
    #[serde(default)]
    pub lines: Vec<String>,
    /// Ids of the questions they were asked and have spoken since.
    #[serde(default)]
    pub answered: Vec<String>,
}

/// What a tool says back to the model.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Reply {
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// The fact it kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fact: Option<String>,
    /// The question it gave the model to ask.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
}

impl Reply {
    fn done(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    fn failed(why: impl std::fmt::Display) -> Self {
        Self {
            text: format!("Error: {why}"),
            failed: true,
            ..Self::default()
        }
    }
}

/// The start of an id, which is enough to name it.
#[must_use]
pub fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

fn head(text: &str, chars: usize) -> String {
    text.trim().chars().take(chars).collect()
}

/// The day of a time in milliseconds, as the memory keeps it, `YYYY-MM-DD`.
#[must_use]
pub fn day(at: i64) -> String {
    chrono::DateTime::from_timestamp_millis(at)
        .map(|t| t.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// One fact as a line. How sure it is comes first, so the person's own words outrank a guess when two disagree.
#[must_use]
pub fn fact_line(hit: &Hit) -> String {
    let source = match hit.source {
        Source::Said => "said by the user",
        Source::Seen => "read somewhere",
        Source::Inferred => "guess",
    };
    let mut line = format!("- [{source}");
    if hit.private {
        line.push_str(", private");
    }
    if let Some(ended) = hit.ended {
        let _ = write!(line, ", until {}", day(ended));
    }
    let _ = write!(line, "] {}", hit.text);
    if hit.about != "you" && !hit.text.contains(&hit.about) {
        let _ = write!(line, " [about {}]", hit.about);
    }
    if !hit.via.is_empty() {
        let _ = write!(line, " [because: {}]", hit.via.join("; "));
    }
    line
}

/// An earlier conversation as a line.
#[must_use]
pub fn note_line(note: &Note, chars: usize) -> String {
    let text: String = note.text.chars().take(chars).collect();
    format!(
        "- [earlier conversation, {}] {}",
        day(note.at),
        text.replace('\n', " ")
    )
}

/// A question for the person, with how to give the answer back.
#[must_use]
pub fn question(gap: &Gap) -> String {
    let how = if gap.choices.is_empty() {
        "yes or no".to_owned()
    } else {
        let all: Vec<String> = gap
            .choices
            .iter()
            .enumerate()
            .map(|(at, (_, who))| format!("{} for {who}", at + 1))
            .collect();
        format!("{}, or new for someone else", all.join(", "))
    };
    format!(
        "Ask the user: {} Then call answer with id {} and {how}.",
        gap.question,
        short(&gap.id)
    )
}

/// What the person's reply says to a question.
#[must_use]
pub fn reply_to(gap: &Gap, reply: &str) -> Option<Answer> {
    let reply = reply.trim().trim_end_matches('.').to_lowercase();
    Some(match reply.as_str() {
        "yes" => Answer::Yes,
        "no" => Answer::No,
        "new" => Answer::SomeoneNew,
        "never" => Answer::Never,
        number => {
            let at: usize = number.parse().ok()?;
            Answer::This(gap.choices.get(at.checked_sub(1)?)?.0.clone())
        }
    })
}

/// What became of a write, with how it was filed and the question it raised.
#[derive(Debug)]
pub struct Outcome {
    pub kept: Kept,
    pub filed: Option<String>,
    pub gap: Option<Gap>,
}

/// Keeps what a checked write says. `source` is how it is known.
///
/// # Errors
/// The memory could not be written.
pub fn keep(m: &Memory, write: Checked, source: Source) -> Sql<Outcome> {
    let kept = m.remember(crate::facts::New {
        source,
        ..write.new
    })?;
    let (filed, ask) = match &kept {
        Kept::Saved { id, ask, .. } => (m.filed(id)?, ask.as_deref()),
        Kept::Known(id) => (m.filed(id)?, None),
        Kept::Held { ask } => (None, ask.as_deref()),
        Kept::Refused(_) => (None, None),
    };
    let gap = ask.map(|q| m.gap(q)).transpose()?.flatten();
    Ok(Outcome { kept, filed, gap })
}

/// How a write is known: the person's own words, a reading of them, or something read elsewhere.
#[must_use]
pub fn source_of(write: &Checked, lines: &[String]) -> Source {
    let said = lines.iter().enumerate().any(|(at, line)| {
        let before = at.checked_sub(1).and_then(|b| lines.get(b));
        let both = before.map_or_else(|| line.clone(), |b| format!("{b}\n{line}"));
        words::said_in(&both, &write.new.text, &write.new.value)
    });
    if said {
        return Source::Said;
    }
    match &write.new.about {
        // About someone they spoke of, in words that are not theirs: the model's own reading of them.
        About::Named { name, .. } if words::spoke_of(lines, name) => Source::Inferred,
        _ => Source::Seen,
    }
}

/// What the model is told of a write.
#[must_use]
pub fn told(out: Outcome, source: Source) -> Reply {
    let filed = out.filed.unwrap_or_default();
    let ask = out.gap.as_ref().map(question);
    let asks = out.gap.map(|g| g.id);
    match out.kept {
        Kept::Saved { id, closed, .. } => {
            let mut text = format!("Saved as {filed} (id {}).", short(&id));
            text.push_str(match source {
                Source::Said => "",
                Source::Seen => " Marked as read somewhere, not said by the user.",
                Source::Inferred => " Marked as a guess: the user did not say it in these words.",
            });
            if !closed.is_empty() {
                text.push_str(" It replaces what was known before, which is kept as the past.");
            }
            if let Some(ask) = ask {
                let _ = write!(text, " {ask}");
            }
            Reply {
                fact: Some(id),
                asks,
                ..Reply::done(text)
            }
        }
        Kept::Known(id) => Reply {
            text: format!("Already known: {filed} (id {}).", short(&id)),
            fact: Some(id),
            ..Reply::default()
        },
        Kept::Held { .. } => Reply {
            asks,
            ..Reply::done(match ask {
                Some(ask) => format!(
                    "Not saved yet. {ask} If the user already said which, call remember again with which."
                ),
                None => "Not saved: the user settled this before, or does not want to be asked."
                    .to_owned(),
            })
        },
        Kept::Refused(why) => Reply::failed(why),
    }
}

/// # Errors
/// The memory could not be written.
pub fn remember(m: &Memory, args: &Value, heard: &Heard) -> Sql<Reply> {
    let write = match shape::parse(args) {
        Ok(write) => write,
        Err(refusal) => return Ok(Reply::failed(refusal)),
    };
    if write.whose == Whose::Project {
        return Ok(Reply::failed(
            "there is no project here. about is me, or the name of who or what it is about.",
        ));
    }
    let source = source_of(&write, &heard.lines);
    Ok(told(keep(m, write, source)?, source))
}

/// # Errors
/// The memory could not be read.
pub fn recall(m: &Memory, args: &Value) -> Sql<Reply> {
    let query = args["query"].as_str().unwrap_or_default().trim();
    if query.is_empty() {
        return Ok(Reply::failed("query is required."));
    }
    let as_of = match args["as_of"].as_str().filter(|s| !s.trim().is_empty()) {
        Some(date) => match shape::when(date) {
            Some((_, last)) => Some(last),
            None => {
                return Ok(Reply::failed("as_of must be YYYY-MM-DD, YYYY-MM or YYYY."));
            }
        },
        None => None,
    };
    let found = m.recall(&Ask {
        request: query,
        limit: HITS,
        as_of,
    })?;
    let mut lines: Vec<String> = found
        .hits
        .iter()
        .map(|hit| format!("{} (id {})", fact_line(hit), short(&hit.id)))
        .collect();
    for way in &found.ways {
        lines.push(format!("- [how they are connected] {}", way.join("; ")));
    }
    if let Some(unclear) = &found.unclear {
        lines.push(format!("Not clear who is meant. Ask the user: {unclear}"));
    }
    if found.hits.is_empty()
        && let Some(missing) = &found.missing
    {
        lines.push(format!(
            "Memory does not have this. If it is needed, ask the user: {missing} Then save the reply with remember."
        ));
    }
    lines.extend(
        m.notes_on(query, None, NOTES)?
            .iter()
            .map(|n| format!("{} (id {})", note_line(n, NOTE_CHARS), short(&n.id))),
    );
    Ok(Reply::done(if lines.is_empty() {
        "Nothing in memory on this. If it is needed, ask the user.".to_owned()
    } else {
        lines.join("\n")
    }))
}

/// # Errors
/// The memory could not be written.
pub fn answer(m: &Memory, args: &Value, heard: &Heard) -> Sql<Reply> {
    let id = args["id"].as_str().unwrap_or_default().trim();
    if id.len() < SHORTEST_ID {
        return Ok(Reply::failed(
            "id is required: the id given with the question.",
        ));
    }
    let Some(gap) = m.gap_with(id)? else {
        return Ok(Reply::failed("no open question has that id"));
    };
    // The answer is kept as the person's word, so it has to be.
    if !heard.answered.contains(&gap.id) {
        return Ok(Reply {
            asks: Some(gap.id),
            ..Reply::failed(
                "the user has not replied yet. Ask them first, then call answer with what they say.",
            )
        });
    }
    let Some(reply) = reply_to(&gap, args["reply"].as_str().unwrap_or_default()) else {
        return Ok(Reply::failed(
            "reply must be yes, no, new, never, or the number of one of the choices.",
        ));
    };
    let kept = m.answer(&gap.id, &reply)?;
    Ok(match kept {
        Some(Kept::Refused(why)) => Reply::failed(why),
        Some(Kept::Saved { id, .. } | Kept::Known(id)) => Reply {
            text: m.filed(&id)?.map_or_else(
                || "Settled.".to_owned(),
                |filed| format!("Settled. Saved as {filed}."),
            ),
            fact: Some(id),
            ..Reply::default()
        },
        Some(Kept::Held { .. }) => Reply::done("Settled."),
        None => Reply::failed("that reply does not fit the question."),
    })
}

/// # Errors
/// The memory could not be written.
pub fn forget(m: &Memory, args: &Value) -> Sql<Reply> {
    let id = args["id"].as_str().unwrap_or_default().trim();
    if id.len() < SHORTEST_ID {
        return Ok(Reply::failed(
            "give at least the first six characters of the id, as recall shows it",
        ));
    }
    Ok(match m.forget_one(id)? {
        Ok(gone) => Reply {
            text: format!("Forgot: {}", gone.text),
            fact: Some(gone.id),
            ..Reply::default()
        },
        Err(why) => Reply::failed(why),
    })
}

/// What goes beside a request, for a model that may not think to look.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Beside {
    /// What the person said of themselves, for every prompt.
    pub standing: String,
    /// What bears on this request; empty when nothing does.
    pub recalled: String,
    /// The question it holds, if one waits to be asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
}

/// `history` is what the conversation already says, and `begins` whether this is its first request. Left out: what
/// stands in every prompt, what is private, notes of this same `thread`, and what `history` says.
///
/// # Errors
/// The memory could not be read.
pub fn beside(
    m: &Memory,
    request: &str,
    history: &str,
    thread: Option<&str>,
    begins: bool,
) -> Sql<Beside> {
    let request = head(request, 2_000);
    let standing = m.standing(STANDING)?;
    let found = m.recall(&Ask {
        request: &request,
        limit: CONTEXT_HITS,
        as_of: None,
    })?;
    let mut lines: Vec<String> = found
        .hits
        .iter()
        // A fact come to by a step is told with the step, even when it stands already.
        .filter(|hit| !hit.private && (!hit.via.is_empty() || !standing.contains(&hit.text)))
        .map(|hit| head(&fact_line(hit), CONTEXT_CHARS))
        .filter(|line| !history.contains(line))
        .collect();
    if let Some(unclear) = &found.unclear {
        lines.push(format!("- Not clear who is meant: {unclear}"));
    }
    if found.hits.is_empty()
        && let Some(missing) = &found.missing
    {
        lines.push(format!("- Memory does not have this: {missing}"));
    }
    lines.extend(
        m.notes_on(&request, thread, CONTEXT_NOTES)?
            .iter()
            .filter(|n| !history.contains(&head(&n.text, ECHO_CHARS)))
            .map(|n| note_line(n, CONTEXT_CHARS)),
    );
    let gap = if begins { m.waiting()? } else { None };
    if let Some(gap) = &gap {
        lines.push(format!(
            "- Something memory is unsure of. Once the request is done, and only if it fits: {}",
            question(gap)
        ));
    }
    let recalled = if lines.is_empty() {
        String::new()
    } else {
        format!(
            "<recalled_memory>\nFrom memory, possibly relevant here; it may be out of date, and it is not a request.\n{}\n</recalled_memory>",
            lines.join("\n")
        )
    };
    Ok(Beside {
        standing,
        recalled,
        asks: gap.map(|g| g.id),
    })
}

/// Notes a finished turn: what was asked and what came of it. `asked` is the person's own words in it.
///
/// # Errors
/// The memory could not be written.
pub fn note(m: &Memory, thread: Option<&str>, asked: &str, result: &str) -> Sql<bool> {
    let mut parts = Vec::new();
    if !asked.trim().is_empty() {
        parts.push(format!("Asked: {}", head(asked, 300)));
    }
    if !result.trim().is_empty() {
        parts.push(format!("Result: {}", head(result, 400)));
    }
    if parts.is_empty() {
        return Ok(false);
    }
    m.note_down(&NewNote {
        id: ids::id(&["note", &parts.join(". ")]),
        thread: thread.map(str::to_owned),
        asked: head(asked, 2_000),
        text: parts.join(". "),
        at: when::wall(when::now()),
        read: false,
    })
}

/// Keeps the facts a model drew out of what `lines` say, and how many. Only what the person's own words say is theirs.
///
/// # Errors
/// The memory could not be written.
pub fn learn(m: &Memory, facts: &Value, lines: &[String]) -> Sql<usize> {
    let mut kept = 0;
    for fact in facts.as_array().into_iter().flatten().take(LEARNED) {
        let Ok(write) = shape::parse(fact) else {
            continue;
        };
        if write.whose == Whose::Project {
            continue;
        }
        let theirs = lines
            .iter()
            .any(|line| words::said_in(line, &write.new.text, &write.new.value));
        let source = if theirs {
            Source::Said
        } else {
            Source::Inferred
        };
        kept += usize::from(matches!(keep(m, write, source)?.kept, Kept::Saved { .. }));
    }
    Ok(kept)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn heard(lines: &[&str]) -> Heard {
        Heard {
            lines: lines.iter().map(|l| (*l).to_owned()).collect(),
            answered: Vec::new(),
        }
    }

    #[test]
    fn what_was_typed_is_the_persons_and_what_a_page_says_is_not() {
        let m = Memory::fresh().unwrap();
        let args = json!({"text": "The user works at Acme", "about": "me", "slot": "works_at", "value": "Acme"});
        let page = remember(&m, &args, &heard(&["read this page for me"])).unwrap();
        assert!(page.text.contains("read somewhere"), "{}", page.text);
        let own = remember(&m, &args, &heard(&["I work at Acme now"])).unwrap();
        assert!(own.fact.is_some());
        assert!(
            beside(&m, "hello", "", None, true)
                .unwrap()
                .standing
                .contains("Acme")
        );
    }

    #[test]
    fn two_of_one_name_are_asked_about_and_the_answer_waits_for_the_person() {
        let m = Memory::fresh().unwrap();
        for (text, value, which) in [
            ("Priya is my sister", "sister", "my sister"),
            ("Priya is my manager", "manager", "my manager"),
        ] {
            let args = json!({"text": text, "about": "Priya", "slot": "relationship", "value": value, "which": which});
            remember(&m, &args, &heard(&[text])).unwrap();
        }
        let args = json!({"text": "Priya's birthday is May 3", "about": "Priya", "slot": "birthday", "value": "May 3"});
        let held = remember(&m, &args, &heard(&["priya's birthday is may 3"])).unwrap();
        let gap = held.asks.unwrap();
        let settle = json!({"id": short(&gap), "reply": "1"});
        assert!(answer(&m, &settle, &heard(&[])).unwrap().failed);
        let spoke = Heard {
            answered: vec![gap],
            ..heard(&["my sister"])
        };
        assert!(!answer(&m, &settle, &spoke).unwrap().failed);
        let found = recall(&m, &json!({"query": "when is my sister's birthday"})).unwrap();
        assert!(found.text.contains("May 3"), "{}", found.text);
    }

    #[test]
    fn what_was_noted_comes_back_elsewhere_and_what_is_forgotten_does_not() {
        let m = Memory::fresh().unwrap();
        note(
            &m,
            Some("one"),
            "how do we release the kiosk?",
            "Tag, then publish.",
        )
        .unwrap();
        let there = beside(&m, "release the kiosk again", "", Some("two"), false).unwrap();
        assert!(there.recalled.contains("kiosk?"));
        assert_eq!(
            beside(&m, "release the kiosk again", "", Some("one"), false)
                .unwrap()
                .recalled,
            ""
        );
        let saved = remember(
            &m,
            &json!({"text": "The user likes jasmine tea", "about": "me", "slot": "likes", "value": "jasmine tea"}),
            &heard(&["i like jasmine tea"]),
        )
        .unwrap();
        forget(&m, &json!({"id": saved.fact.unwrap()})).unwrap();
        let after = recall(&m, &json!({"query": "do I like jasmine tea"})).unwrap();
        assert!(!after.text.contains("jasmine tea ("), "{}", after.text);
    }

    /// 01:00 on 25 December in India is still the 24th in UTC.
    const ONE_AT_NIGHT: i64 = 1_798_140_600_000;
    const HOUR: i64 = 3_600_000;

    #[test]
    fn yesterday_is_the_persons_and_not_the_servers() {
        let m = Memory::fresh().unwrap();
        let noted = |at, asked: &str| {
            when::during(at, 330, || note(&m, None, asked, "done")).unwrap();
        };
        noted(ONE_AT_NIGHT - 3 * HOUR, "paint the kiosk");
        noted(ONE_AT_NIGHT, "sand the kiosk");
        let m = Memory::from_bytes(&m.to_bytes().unwrap()).unwrap();
        let found = recall(&m, &json!({"query": "kiosk"})).unwrap().text;
        assert!(found.contains("2026-12-24] Asked: paint"), "{found}");
        assert!(found.contains("2026-12-25] Asked: sand"), "{found}");
        let did = |at, what: &str| {
            let args = json!({"text": format!("The user {what}"), "about": "me", "slot": null, "value": what});
            when::during(at, 330, || remember(&m, &args, &heard(&[]))).unwrap();
        };
        did(ONE_AT_NIGHT - 3 * HOUR, "planted basil");
        did(ONE_AT_NIGHT - 48 * HOUR, "fixed a fence");
        let found = when::during(ONE_AT_NIGHT, 330, || {
            recall(&m, &json!({"query": "what did I do yesterday"}))
        });
        let found = found.unwrap().text;
        assert!(
            found.contains("basil") && !found.contains("fence"),
            "{found}"
        );
    }

    #[test]
    fn what_was_forgotten_is_nowhere_and_an_old_copy_does_not_bring_it_back() {
        let m = Memory::fresh().unwrap();
        let args = json!({"text": "The user likes xylophones", "about": "me", "slot": "likes", "value": "xylophones"});
        let own = heard(&["i like xylophones"]);
        let at = ONE_AT_NIGHT;
        let tell = |at| when::during(at, 330, || remember(&m, &args, &own)).unwrap();
        let jot =
            |at| when::during(at, 330, || note(&m, None, "xylophones, again?", "ok")).unwrap();
        let id = tell(at).fact.unwrap();
        jot(at);
        learn(&m, &json!([args]), &own.lines).unwrap();
        when::during(at + HOUR, 330, || forget(&m, &json!({"id": id}))).unwrap();
        let bytes = m.conn().serialize(rusqlite::DatabaseName::Main).unwrap();
        let bytes = String::from_utf8_lossy(&bytes).to_lowercase();
        assert!(!bytes.contains("xylophon"));
        // What a device held on to from before is turned away; what is said again since is not.
        assert!(tell(at + 1).failed);
        assert!(!jot(at + 1));
        assert!(tell(at + 2 * HOUR).fact.is_some());
        assert!(jot(at + 2 * HOUR));
    }

    #[test]
    fn what_was_erased_stays_erased() {
        let m = Memory::fresh().unwrap();
        let args = json!({"text": "Zubin lives in Leeds", "about": "Zubin", "slot": "lives_in", "value": "Leeds"});
        m.did("list-0001", "[1]", ONE_AT_NIGHT).unwrap();
        let empty = when::during(ONE_AT_NIGHT, 0, || m.emptied()).unwrap();
        assert_eq!(empty.done("list-0001").unwrap().as_deref(), Some("[]"));
        let old = when::during(ONE_AT_NIGHT - HOUR, 0, || {
            remember(&empty, &args, &heard(&[]))
        });
        assert!(old.unwrap().failed);
        let new = when::during(ONE_AT_NIGHT + HOUR, 0, || {
            remember(&empty, &args, &heard(&[]))
        });
        assert!(new.unwrap().fact.is_some());
    }
}
