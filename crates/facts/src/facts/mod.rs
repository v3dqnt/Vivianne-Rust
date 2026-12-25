//! The rebuilt memory: facts about someone or something, each in a named slot, kept in one table.
//!
//! What it promises, and where: two people with one name are never mixed (`people`), a changed fact closes the old one
//! instead of piling up beside it (`remember`), a weaker source never replaces a stronger one, what is unclear
//! becomes a question (`gaps`), and recall needs no network (`recall`),
//! and what follows from several facts is worked out when asked, never stored (`links`). See docs/plans/memory-rebuild.md.

mod asked;
mod device;
mod gaps;
pub mod ids;
mod import;
mod links;
mod notes;
pub(crate) mod people;
mod reading;
mod recall;
mod seek;
pub mod slots;
mod store;
mod ties;
mod unsaid;
pub mod when;
mod whose;

use std::path::Path;
use std::sync::Mutex;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::defense;
pub use device::List;
pub use gaps::{Answer, Gap};
pub use import::{Brought, Known, Past};
pub use notes::{Forgotten, NewNote, Note};
pub use recall::{Ask, Found, Hit};
use slots::{Holds, Slot};
use store::{ME, Sql};
use when::now;
use whose::Ends;

/// How a fact is known, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Worked out from something else.
    Inferred = 1,
    /// Read somewhere: a page, an email, a file. Never more than this, whatever the text claims.
    Seen = 2,
    /// The person said it.
    Said = 3,
}

impl Source {
    fn from_rank(rank: i64) -> Self {
        match rank {
            3 => Self::Said,
            2 => Self::Seen,
            _ => Self::Inferred,
        }
    }
}

/// Who or what a fact is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum About {
    /// The person; in a project's memory, the project.
    Me,
    Named {
        name: String,
        /// `person`, `project`, `company`, `place`, `school`, `pet` or `thing`.
        /// Empty when it was not said: then whoever is known by the name, or else a person.
        kind: String,
        /// What sets them apart from others of that name, as said: "my sister", "from Acme".
        hint: Option<String>,
    },
    /// Someone already known, by id.
    Known(String),
}

/// A fact to keep. Times are milliseconds since 1970.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct New {
    pub about: About,
    /// For who someone is, whose: in "Rahul is Priya's husband", Priya. `None` is the person's own.
    #[serde(default)]
    pub of: Option<About>,
    /// See [`slots`]. A name that is no slot is dropped and the fact kept as text.
    pub slot: Option<String>,
    /// The slot's value on its own: "Acme".
    pub value: String,
    /// The fact as a sentence.
    pub text: String,
    pub source: Source,
    pub began: Option<i64>,
    /// Set when it is no longer true: "I used to work at Globex".
    pub ended: Option<i64>,
    /// When it was told, if not now. Of two values the one told later stands, whenever each began.
    pub learned: Option<i64>,
    /// The words it came from.
    pub evidence: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fact {
    pub(crate) row: i64,
    pub(crate) id: String,
    pub(crate) subject: i64,
    /// Who or what its value names, when that is known of too. This is what links one thing to another.
    pub(crate) object: Option<i64>,
    pub(crate) slot: Option<String>,
    /// For comparing.
    pub(crate) value: String,
    /// The value as it was written.
    pub(crate) shown: String,
    pub(crate) text: String,
    pub(crate) source: Source,
    pub(crate) began: i64,
    pub(crate) ended: Option<i64>,
    pub(crate) learned: i64,
    pub(crate) private: bool,
    pub(crate) evidence: Option<String>,
}

/// What became of a fact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// Kept. `ask` is a question it raised ("is that the same Priya?"), `closed` what it replaced.
    Saved {
        id: String,
        closed: Vec<String>,
        ask: Option<String>,
    },
    /// Already known.
    Known(String),
    /// Not kept until this is answered.
    /// `None` when it was asked before and the person settled it.
    Held { ask: Option<String> },
    /// Not kept, and why.
    Refused(&'static str),
}

/// One person's, or one project's, memory.
#[derive(Debug)]
pub struct Memory {
    conn: Connection,
    /// The standing facts as last written out, and the revision they were written at.
    standing: Mutex<Option<(i64, usize, String)>>,
}

impl Memory {
    /// # Errors
    /// The file could not be opened or is not a memory.
    pub fn open(path: &Path) -> Sql<Self> {
        Ok(Self {
            conn: store::open(path)?,
            standing: Mutex::default(),
        })
    }

    pub(crate) fn on(conn: Connection) -> Sql<Self> {
        Ok(Self {
            conn: store::ready(conn)?,
            standing: Mutex::default(),
        })
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Runs `work` as one change: all of it, or none.
    fn change<T>(&self, work: impl FnOnce(&Connection) -> Sql<T>) -> Sql<T> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let done = work(&tx)?;
        tx.commit()?;
        Ok(done)
    }

    /// Keeps a fact, or says why not, or what has to be asked first.
    ///
    /// # Errors
    /// The file could not be written.
    #[allow(clippy::needless_pass_by_value)] // callers make it for this
    pub fn remember(&self, new: New) -> Sql<Kept> {
        self.change(|conn| keep(conn, &new))
    }

    /// Keeps many as one change, for an import.
    ///
    /// # Errors
    /// The file could not be written; then none is kept.
    pub fn remember_all(&self, facts: impl IntoIterator<Item = New>) -> Sql<Vec<Kept>> {
        self.change(|conn| facts.into_iter().map(|new| keep(conn, &new)).collect())
    }

    /// Removes a fact everywhere. Whether there was one.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn forget(&self, id: &str) -> Sql<bool> {
        let was = self.change(|conn| store::forget(conn, id))?;
        store::wipe_journal(&self.conn)?;
        Ok(was)
    }

    /// What is worth knowing in every conversation: what the person said of themselves and how they like to work. At
    /// most `chars` characters. Written out again only after a change.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn standing(&self, chars: usize) -> Sql<String> {
        let rev = store::rev(&self.conn)?;
        let mut last = self
            .standing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((at, size, text)) = &*last
            && (*at, *size) == (rev, chars)
        {
            return Ok(text.clone());
        }
        let facts = store::facts(
            &self.conn,
            "facts f WHERE f.subject = ?1 AND f.ended IS NULL AND f.private = 0 AND f.source = 3
             ORDER BY coalesce(f.slot IN ('rule', 'prefers', 'full_name', 'works_at', 'lives_in'), 0) DESC,
                      f.learned DESC LIMIT 200",
            [ME],
        )?;
        let mut text = String::new();
        for fact in facts {
            if text.chars().count() + fact.text.chars().count() + 3 <= chars {
                text.push_str("- ");
                text.push_str(&fact.text);
                text.push('\n');
            }
        }
        *last = Some((rev, chars, text.clone()));
        Ok(text)
    }
}

fn hidden(new: &New) -> bool {
    let named = |about: Option<&About>| match about {
        Some(About::Named { name, hint, .. }) => {
            format!("{name}\n{}", hint.as_deref().unwrap_or(""))
        }
        _ => String::new(),
    };
    let (about, of) = (named(Some(&new.about)), named(new.of.as_ref()));
    [
        new.text.as_str(),
        new.value.as_str(),
        &about,
        &of,
        new.evidence.as_deref().unwrap_or(""),
    ]
    .iter()
    .any(|t| defense::screen(t, defense::Policy::Block).is_none())
}

/// Whether it says something sensitive of a person. A project's settings may be "disabled", its debt "technical".
fn touchy(new: &New) -> bool {
    match &new.about {
        About::Named { name, kind, .. } => {
            ["person", ""].contains(&kind.as_str()) && slots::touchy(&new.text, name)
        }
        _ => slots::touchy(&new.text, ""),
    }
}

fn keep(conn: &Connection, new: &New) -> Sql<Kept> {
    let slot = new.slot.as_deref().and_then(slots::find);
    if new.text.trim().is_empty() {
        return Ok(Kept::Refused("There is nothing to remember."));
    }
    if hidden(new) {
        return Ok(Kept::Refused(
            "That holds a secret or a card or ID number. Those are never kept.",
        ));
    }
    if new.source != Source::Said && (slot.is_some_and(|s| s.sensitive) || touchy(new)) {
        return Ok(Kept::Refused(
            "Health, belief, politics, sexuality and money are kept only when the person says them.",
        ));
    }
    if unsaid::fact(conn, new, new.learned.unwrap_or_else(now))? {
        return Ok(Kept::Refused("This was forgotten after it was said."));
    }
    match whose::ends(conn, new, slot)? {
        Ok(ends) => file(conn, new, slot, ends),
        Err(kept) => Ok(kept),
    }
}

/// A value for comparing. Its signs count: C, C++ and C# are three things.
fn compared(slot: Option<&Slot>, shown: &str) -> String {
    if slot.is_some_and(|s| s.holds == Holds::Identity) {
        return people::relation(shown);
    }
    let words: Vec<String> = shown.split_whitespace().map(str::to_lowercase).collect();
    words.join(" ").trim_end_matches('.').to_owned()
}

/// Puts a fact in its place, once it is known whose it is.
fn file(
    conn: &Connection,
    new: &New,
    slot: Option<&'static Slot>,
    Ends { subject, to, ask }: Ends,
) -> Sql<Kept> {
    let learned = new.learned.unwrap_or_else(now);
    let text = new.text.trim().to_owned();
    let shown = match new.value.trim() {
        "" => text.clone(),
        value => value.to_owned(),
    };
    let mut fact = Fact {
        row: 0,
        id: ids::id(&["fact", new.slot.as_deref().unwrap_or(""), &shown, &text]),
        subject,
        object: to,
        slot: slot.map(|s| s.name.to_owned()),
        value: compared(slot, if slot.is_some() { &shown } else { &text }),
        shown,
        private: slot.is_some_and(|s| s.sensitive) || touchy(new),
        text,
        source: new.source,
        began: new.began.unwrap_or_else(|| when::wall(learned)),
        ended: new.ended,
        learned,
        evidence: new.evidence.clone(),
    };
    if fact.ended.is_none()
        && let Some(same) = store::facts(
            conn,
            "facts f WHERE f.subject = ?1 AND f.slot IS ?2 AND f.value = ?3 AND f.ended IS NULL
               AND (?4 IS NULL OR f.object = ?4) LIMIT 1",
            rusqlite::params![subject, fact.slot, fact.value, to],
        )?
        .pop()
    {
        // Said again, it is as fresh as anything told since.
        if fact.source >= same.source {
            let rev = store::tick(conn)?;
            conn.execute(
                "UPDATE facts SET source = ?2, evidence = coalesce(?3, evidence), learned = max(learned, ?4), rev = ?5
                 WHERE id = ?1",
                rusqlite::params![same.row, fact.source as i64, fact.evidence, learned, rev],
            )?;
        }
        return Ok(Kept::Known(same.id));
    }
    let mut closed = Vec::new();
    if let Some(slot) = slot.filter(|s| {
        matches!(s.holds, Holds::One | Holds::Fixed)
            || (s.holds == Holds::OnePerThing && subject != ME)
    }) && fact.ended.is_none()
    {
        let held = store::facts(
            conn,
            "facts f WHERE f.subject = ?1 AND f.slot = ?2 AND f.ended IS NULL",
            rusqlite::params![subject, slot.name],
        )?;
        for old in held {
            let stands = old.source > fact.source
                || (slot.holds == Holds::Fixed && old.source == fact.source);
            if stands {
                let from = if fact.source == Source::Said {
                    "and now"
                } else {
                    "and something I read says"
                };
                let ask = format!(
                    "I have \"{}\", {from} \"{}\". Is the new one right?",
                    old.text, fact.text
                );
                let asked = gaps::clash(conn, new, &old, &ask)?;
                return Ok(Kept::Held {
                    ask: asked.then_some(ask),
                });
            }
            if learned < old.learned && fact.source == old.source {
                // Told before what is held now, as an import may bring: it goes behind it.
                fact.ended = Some(old.began.max(fact.began));
            } else {
                store::close(conn, &old.id, fact.began.max(old.began), &fact.id)?;
                closed.push(old.id);
            }
        }
    }
    // What is private links nothing: nobody is found by it.
    if let Some(kind) = slot.and_then(Slot::leads_to).filter(|_| !fact.private) {
        fact.object = people::named(conn, &fact.shown, kind)?.filter(|id| *id != subject);
    }
    store::insert(conn, &fact)?;
    gaps::placed(conn, new)?;
    if let Some(slot) = slot {
        gaps::filled(conn, subject, slot.name)?;
    }
    if let Some(to) = to {
        gaps::filled(conn, to, &gaps::tie_slot(&fact.value))?;
    }
    Ok(Kept::Saved {
        id: fact.id,
        closed,
        ask,
    })
}

#[cfg(test)]
mod tests;
