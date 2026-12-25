//! What memory does not know and could ask. A question is kept once however often it comes up, and one the person
//! waved away is never asked again.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::slots::Slot;
use super::store::{self, ME, Sql, tick};
use super::whose::introduced;
use super::{About, Fact, Kept, Memory, New, Source, keep, people, ties};
use sha2::{Digest, Sha256};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Body {
    /// Whose is this fact? With `far`, whom does it tie them to?
    Who {
        new: New,
        #[serde(default)]
        far: bool,
    },
    /// Are these two one person?
    Same { known: String, new: String },
    /// Which of these is right?
    Clash { new: New, old: String },
    /// What is it?
    Missing { subject: String, slot: String },
}

/// A question worth asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub id: String,
    pub question: String,
    /// How often it got in the way.
    pub asked_for: i64,
    /// Whom it may be about, by id, with what sets each apart. Empty for a yes or no.
    pub choices: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// This one, by the id of a person in memory.
    This(String),
    /// Someone not known yet.
    SomeoneNew,
    /// Do not ask about this again.
    Never,
}

/// Whether it may be asked: not when it was settled before.
fn open(conn: &Connection, about: &str, question: &str, body: &Body) -> Sql<bool> {
    let rev = tick(conn)?;
    let body = serde_json::to_string(body)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    let changed = conn.prepare_cached(
        "INSERT INTO gaps (uid, about, question, body, asked_for, state, rev) VALUES (?1, ?2, ?3, ?4, 1, 'open', ?5)
         ON CONFLICT(about) DO UPDATE SET asked_for = asked_for + 1, rev = excluded.rev,
             question = excluded.question, body = excluded.body
         WHERE state = 'open'",
    )?
    .execute(params![
        uuid::Uuid::new_v4().to_string(),
        about,
        question,
        body,
        rev
    ])?;
    Ok(changed > 0)
}

/// A question is found again by what it is about. The person's words go in as a hash: a settled question stays, and
/// what they said must not stay with it.
fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

fn who_key(name: &str, new: &New, far: bool) -> String {
    let words = hash(&format!("{name}\n{far}\n{}", people::norm(&new.text)));
    format!("who:{words}")
}

pub(super) fn who(conn: &Connection, name: &str, new: &New, far: bool, ask: &str) -> Sql<bool> {
    let about = who_key(name, new, far);
    let mut new = new.clone();
    // It was told now, however long the answer takes.
    new.learned.get_or_insert(super::now());
    open(conn, &about, ask, &Body::Who { new, far })
}

/// Whether it is still being asked if there is another `name`: then the one known may not be who is meant. What was
/// only read raises no doubt about the person's own words; what a model made of those words does.
pub(super) fn doubted(conn: &Connection, name: &str, source: Source) -> Sql<bool> {
    let bodies: Vec<String> = conn
        .prepare_cached("SELECT body FROM gaps WHERE state = 'open' AND about LIKE 'who:%'")?
        .query_map([], |r| r.get(0))?
        .collect::<Sql<_>>()?;
    Ok(bodies.iter().any(|body| {
        let Ok(Body::Who { new, far }) = serde_json::from_str(body) else {
            return false;
        };
        let counts = source != Source::Said || new.source != Source::Seen;
        counts && matches!(end(&new, far), About::Named { name: held, .. } if people::norm(held) == name)
    }))
}

/// `new` with one of its ends settled by the person's answer. What was asked was who someone is to them, so a guess at
/// that is a guess no more.
fn settled_as(mut new: New, far: bool, id: String) -> New {
    if new.source == Source::Inferred && new.slot.as_deref() == Some("relationship") {
        new.source = Source::Said;
    }
    let known = About::Known(id);
    if far {
        New {
            of: Some(known),
            ..new
        }
    } else {
        New {
            about: known,
            ..new
        }
    }
}

/// The end of `new` that was unclear.
fn end(new: &New, far: bool) -> &About {
    new.of.as_ref().filter(|_| far).unwrap_or(&new.about)
}

pub(super) fn same(conn: &Connection, known: i64, new: i64, ask: &str) -> Sql<bool> {
    let (known, new) = (people::uid(conn, known)?, people::uid(conn, new)?);
    open(
        conn,
        &format!("same:{known}:{new}"),
        ask,
        &Body::Same { known, new },
    )
}

pub(super) fn clash(conn: &Connection, new: &New, old: &Fact, ask: &str) -> Sql<bool> {
    let new = New {
        about: About::Known(people::uid(conn, old.subject)?),
        ..new.clone()
    };
    let old = old.id.clone();
    let about = format!("clash:{old}:{}", hash(&new.value));
    open(conn, &about, ask, &Body::Clash { new, old })
}

fn missing_key(subject: &str, slot: &str) -> String {
    format!("missing:{subject}:{slot}")
}

/// Notes that `slot` was needed and is not known. The question, or `None` when it is one not to ask.
pub(super) fn missing(conn: &Connection, subject: i64, slot: &Slot) -> Sql<Option<String>> {
    if slot.sensitive {
        return Ok(None);
    }
    let ask = if subject == ME {
        format!("What is your {}?", slot.says)
    } else {
        format!("What is {}'s {}?", people::name(conn, subject)?, slot.says)
    };
    needed(conn, subject, slot.name, ask)
}

fn needed(conn: &Connection, subject: i64, slot: &str, ask: String) -> Sql<Option<String>> {
    let uid = people::uid(conn, subject)?;
    let key = missing_key(&uid, slot);
    let never: Option<String> = conn
        .query_row(
            "SELECT uid FROM gaps WHERE about = ?1 AND state = 'never'",
            [&key],
            |r| r.get(0),
        )
        .optional()?;
    if never.is_some() {
        return Ok(None);
    }
    let slot = slot.to_owned();
    open(conn, &key, &ask, &Body::Missing { subject: uid, slot })?;
    Ok(Some(ask))
}

/// Notes that who someone's `label` is was asked for and is not known.
pub(super) fn missing_tie(conn: &Connection, whose: i64, label: &str) -> Sql<Option<String>> {
    let ask = if whose == ME {
        format!("Who is your {label}?")
    } else {
        format!("Who is {}'s {label}?", people::name(conn, whose)?)
    };
    needed(conn, whose, &tie_slot(label), ask)
}

/// What a tie is filed under among the gaps: a wife and a husband are one question.
pub(super) fn tie_slot(label: &str) -> String {
    format!("relationship/{}", ties::kind(label))
}

/// Two people became one and each brought a value for something that has only one, like a birthday. The surer one
/// stands, and the other waits for an answer.
pub(super) fn either(conn: &Connection, stands: &str, other: &str) -> Sql<()> {
    let (Some(old), Some(fact)) = (store::by_id(conn, stands)?, store::by_id(conn, other)?) else {
        return Ok(());
    };
    store::forget(conn, other)?;
    let ask = format!(
        "I have both \"{}\" and \"{}\". Is it the second?",
        old.text, fact.text
    );
    let new = New {
        about: About::Me,
        of: None,
        slot: fact.slot,
        value: fact.shown,
        text: fact.text,
        source: fact.source,
        began: Some(fact.began),
        ended: None,
        learned: Some(fact.learned),
        evidence: fact.evidence,
    };
    clash(conn, &new, &old, &ask)?;
    Ok(())
}

/// Words that were just forgotten may stand in a question ("Priya (your sister)"). It is put again without them.
pub(super) fn reword(conn: &Connection, gone: &str) -> Sql<()> {
    let telling: Vec<(i64, String)> = conn
        .prepare("SELECT id, body FROM gaps WHERE state = 'open' AND instr(lower(question), lower(?1)) > 0")?
        .query_map([gone], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Sql<_>>()?;
    for (gap, body) in telling {
        match serde_json::from_str(&body) {
            Ok(Body::Who { new, .. }) => {
                conn.execute("DELETE FROM gaps WHERE id = ?1", [gap])?;
                keep(conn, &new)?;
            }
            Ok(Body::Same { known, .. }) => {
                if let Some(known) = people::from_uid(conn, &known)? {
                    let name = people::name(conn, known)?;
                    let ask = format!("I know two people called {name}. Are they the same person?");
                    conn.execute(
                        "UPDATE gaps SET question = ?2 WHERE id = ?1",
                        params![gap, ask],
                    )?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// The slot has a value now.
pub(super) fn filled(conn: &Connection, subject: i64, slot: &str) -> Sql<()> {
    let key = missing_key(&people::uid(conn, subject)?, slot);
    conn.prepare_cached("DELETE FROM gaps WHERE about = ?1")?
        .execute([key])?;
    Ok(())
}

/// A fact was kept, so a question about the same words has nothing left to ask.
pub(super) fn placed(conn: &Connection, new: &New) -> Sql<()> {
    for (about, far) in [(Some(&new.about), false), (new.of.as_ref(), true)] {
        if let Some(About::Named { name, .. }) = about {
            conn.prepare_cached("DELETE FROM gaps WHERE about = ?1 AND state = 'open'")?
                .execute([who_key(name, new, far)])?;
        }
    }
    Ok(())
}

/// The first open question `tail` picks.
fn pick(conn: &Connection, tail: &str, values: impl rusqlite::Params) -> Sql<Option<Gap>> {
    let found: Option<(String, String, i64, String)> = conn
        .query_row(
            &format!("SELECT uid, question, asked_for, body FROM gaps WHERE state = 'open' {tail}"),
            values,
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((id, question, asked_for, body)) = found else {
        return Ok(None);
    };
    let mut choices = Vec::new();
    if let Ok(Body::Who { new, far }) = serde_json::from_str(&body)
        && let About::Named { name, .. } = end(&new, far)
    {
        for id in people::called(conn, &people::norm(name))? {
            choices.push((people::uid(conn, id)?, people::known_as(conn, id)?));
        }
    }
    Ok(Some(Gap {
        id,
        question,
        asked_for,
        choices,
    }))
}

impl Memory {
    /// The question most worth asking, if there is one.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn next_gap(&self) -> Sql<Option<Gap>> {
        pick(&self.conn, "ORDER BY asked_for DESC, id LIMIT 1", [])
    }

    /// The question most worth asking that a fact waits for, or two people do.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn waiting(&self) -> Sql<Option<Gap>> {
        pick(
            &self.conn,
            "AND about NOT LIKE 'missing:%' ORDER BY asked_for DESC, id LIMIT 1",
            [],
        )
    }

    /// The open question put in these words.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn gap(&self, question: &str) -> Sql<Option<Gap>> {
        pick(
            &self.conn,
            "AND question = ?1 ORDER BY rev DESC LIMIT 1",
            [question],
        )
    }

    /// The open question whose id starts so.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn gap_with(&self, id: &str) -> Sql<Option<Gap>> {
        pick(
            &self.conn,
            "AND substr(uid, 1, length(?1)) = ?1 LIMIT 1",
            [id],
        )
    }

    /// Settles a question, and keeps what was held for it. `None` when the answer does not fit
    /// the question, which then stays open. A missing value is answered with [`Memory::remember`].
    ///
    /// # Errors
    /// The file could not be written.
    pub fn answer(&self, gap: &str, answer: &Answer) -> Sql<Option<Kept>> {
        let done = self.change(|conn| settle(conn, gap, answer))?;
        store::wipe_journal(&self.conn)?;
        Ok(done)
    }
}

fn settle(conn: &Connection, gap: &str, answer: &Answer) -> Sql<Option<Kept>> {
    let body: Option<String> = conn
        .query_row(
            "SELECT body FROM gaps WHERE uid = ?1 AND state = 'open'",
            [gap],
            |r| r.get(0),
        )
        .optional()?;
    let Some(body) = body.and_then(|b| serde_json::from_str::<Body>(&b).ok()) else {
        return Ok(None);
    };
    let settled = |state: &str| -> Sql<()> {
        let rev = tick(conn)?;
        // The held words go: the answer is what is kept.
        conn.execute(
            "UPDATE gaps SET state = ?2, rev = ?3, body = '', question = '' WHERE uid = ?1",
            params![gap, state, rev],
        )?;
        Ok(())
    };
    let done = |id: String| Some(Kept::Known(id));
    Ok(match (body, answer) {
        (_, Answer::Never) => {
            settled("never")?;
            done(gap.to_owned())
        }
        (Body::Who { new, far }, Answer::This(uid)) => {
            if people::from_uid(conn, uid)?.is_none() {
                return Ok(None);
            }
            conn.execute("DELETE FROM gaps WHERE uid = ?1", [gap])?;
            Some(keep(conn, &settled_as(new, far, uid.clone()))?)
        }
        (Body::Who { new, far }, Answer::SomeoneNew) => {
            let About::Named { name, kind, .. } = end(&new, far) else {
                return Ok(None);
            };
            conn.execute("DELETE FROM gaps WHERE uid = ?1", [gap])?;
            let id = people::add(conn, name, kind)?;
            if !far {
                introduced(conn, &new, id)?;
            }
            let uid = people::uid(conn, id)?;
            Some(keep(conn, &settled_as(new, far, uid))?)
        }
        (Body::Same { known, new }, Answer::Yes) => {
            settled("done")?;
            if let (Some(known), Some(new)) = (
                people::from_uid(conn, &known)?,
                people::from_uid(conn, &new)?,
            ) {
                people::join(conn, new, known)?;
                ask_again(conn, known)?;
            }
            done(known)
        }
        (Body::Same { new, .. }, Answer::No) => {
            settled("never")?;
            done(new)
        }
        (Body::Clash { new, old }, Answer::Yes) => {
            conn.execute("DELETE FROM gaps WHERE uid = ?1", [gap])?;
            // The old one was wrong, or is over. Either way it is not true now.
            store::close(conn, &old, super::when::wall(super::now()), "")?;
            let source = Source::Said;
            Some(keep(
                conn,
                &New {
                    source,
                    learned: None,
                    ..new
                },
            )?)
        }
        (Body::Clash { old, .. }, Answer::No) => {
            settled("done")?;
            done(old)
        }
        _ => None,
    })
}

/// Two people became one, so facts that waited to know which of them was meant may have their answer.
fn ask_again(conn: &Connection, joined: i64) -> Sql<()> {
    let held: Vec<(i64, String)> = conn
        .prepare("SELECT id, body FROM gaps WHERE state = 'open' AND about LIKE 'who:%'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Sql<_>>()?;
    for (gap, body) in held {
        let Ok(Body::Who { new, far }) = serde_json::from_str(&body) else {
            continue;
        };
        let About::Named { name, .. } = end(&new, far) else {
            continue;
        };
        if people::called(conn, &people::norm(name))?.contains(&joined) {
            conn.execute("DELETE FROM gaps WHERE id = ?1", [gap])?;
            keep(conn, &new)?;
        }
    }
    Ok(())
}
