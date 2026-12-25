//! Finding what a request needs, on this device alone. Names lead to the people they belong to, a question's words to
//! the slot it asks for, and the word index covers the rest. A name two people share is narrowed by the rest of the
//! request, and said to be unclear when that does not settle it.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension};

use super::asked::{Lost, Reading};
use super::links::{self, NOW, Proof};
use super::people::{COMMON, words};
use super::reading::read;
use super::store::{self, ME, Sql};
use super::{Fact, Memory, Source, gaps, people, seek};
use crate::temporal;

#[derive(Debug, Clone)]
pub struct Ask<'a> {
    pub request: &'a str,
    pub limit: usize,
    /// What was true at this time, in milliseconds since 1970, instead of now.
    pub as_of: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub id: String,
    /// Whose fact it is, with what sets them apart: "Priya (your sister)".
    pub about: String,
    pub text: String,
    pub source: Source,
    pub began: i64,
    /// When it stopped being true, if it has.
    pub ended: Option<i64>,
    pub private: bool,
    pub evidence: Option<String>,
    /// The facts that led to it, in order, when it was not found directly: "Rahul is Priya's husband". It is then only
    /// as sure as the least sure of them, and private if one of them is.
    pub via: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub hits: Vec<Hit>,
    /// The request fits more than one person: the question that settles it.
    pub unclear: Option<String>,
    /// The request needs something memory does not have: the question that would fill it.
    pub missing: Option<String>,
    /// Asked how two are connected: each way they are, as the facts it goes through.
    pub ways: Vec<Vec<String>>,
}

fn hit(conn: &Connection, fact: Fact, via: &[Fact]) -> Sql<Hit> {
    let via: Vec<&Fact> = via.iter().filter(|f| f.row != fact.row).collect();
    Ok(Hit {
        about: people::known_as(conn, fact.subject)?,
        source: via.iter().map(|f| f.source).fold(fact.source, Ord::min),
        private: fact.private || via.iter().any(|f| f.private),
        via: via.into_iter().map(|f| f.text.clone()).collect(),
        id: fact.id,
        text: fact.text,
        began: fact.began,
        ended: fact.ended,
        evidence: fact.evidence,
    })
}

/// A word found in this many facts says little about which one is meant.
const COMMON_AT: i64 = 2_000;

/// The request as a query for the word index: its rarer words, any of them; when all are common, all together.
/// Words no fact holds are left out.
pub(super) fn query(conn: &Connection, table: &str, words: &[String]) -> Sql<Option<String>> {
    let mut seen = HashSet::new();
    let words: Vec<String> = words
        .iter()
        .filter(|w| !COMMON.contains(&w.as_str()) && seen.insert(w.as_str()))
        .take(24)
        .map(|w| format!("\"{w}\""))
        .collect();
    if words.is_empty() {
        return Ok(None);
    }
    let mut count = conn.prepare_cached(&format!(
        "SELECT count(*) FROM (SELECT 1 FROM {table} WHERE {table} MATCH ?1 LIMIT ?2)"
    ))?;
    let (mut rare, mut common) = (Vec::new(), Vec::new());
    for word in &words {
        let held: i64 = count.query_row(rusqlite::params![word, COMMON_AT], |r| r.get(0))?;
        match held {
            0 => {}
            COMMON_AT.. => common.push(word.as_str()),
            _ => rare.push(word.as_str()),
        }
    }
    Ok(match (rare.is_empty(), common.is_empty()) {
        (true, true) => None,
        (true, false) => Some(common.join(" AND ")),
        (false, _) => Some(rare.join(" OR ")),
    })
}

impl Memory {
    /// What memory holds for a request, best first.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn recall(&self, ask: &Ask<'_>) -> Sql<Found> {
        let conn = &self.conn;
        // What a step goes through has to have been true at the same time.
        let then = ask.as_of.map_or_else(
            || NOW.to_owned(),
            |at| format!(" AND f.began <= {at} AND (f.ended IS NULL OR f.ended > {at})"),
        );
        let it = read(conn, ask.request, &then)?;
        if let Some((a, b)) = it.joins {
            return self.joined(a, b, &it, &then, ask.limit);
        }
        if let Some(found) = self.sought(&it, &then, ask.limit)? {
            return Ok(found);
        }
        let today = chrono::Utc::now().date_naive();
        let window = ask
            .as_of
            .is_none()
            .then(|| temporal::window_of(ask.request, today))
            .flatten();
        // In the query, not after it: old values must not use up the places.
        let when = match (ask.as_of, window) {
            (Some(at), _) => {
                format!(" AND f.began <= {at} AND (f.ended IS NULL OR f.ended > {at})")
            }
            (None, None) if !it.past => " AND f.ended IS NULL".to_owned(),
            _ => String::new(),
        };
        let first = if it.past {
            "f.ended IS NOT NULL"
        } else {
            "f.ended IS NULL"
        };
        let mut rank = Rank::default();
        // "Who is Priya's husband" is answered by the tie itself.
        if it.slots.iter().all(|s| s.name == "relationship") {
            for id in &it.subjects {
                if let Some((last, way)) = it.by.get(id).and_then(|w| w.split_last()) {
                    rank.led([last.clone()], way, 6.0);
                }
            }
        }

        for subject in it.subjects.iter().chain(&it.topics) {
            for slot in &it.slots {
                let direct = store::facts(
                    conn,
                    &format!(
                        "facts f WHERE f.subject = ?1 AND f.slot = ?2{when} ORDER BY {first} DESC, f.began DESC LIMIT 20"
                    ),
                    rusqlite::params![subject, slot.name],
                )?;
                rank.list(direct.clone(), 4.0);
                // One step on: where the company they work at is.
                for fact in &direct {
                    if let Some(object) = fact.object.filter(|id| *id != ME) {
                        let more = store::facts(
                            conn,
                            &format!(
                                "facts f WHERE f.subject = ?1 AND f.slot = 'located_in'{then} LIMIT 2"
                            ),
                            [object],
                        )?;
                        let mut way = it.by.get(subject).cloned().unwrap_or_default();
                        way.push(fact.clone());
                        rank.led(more, &way, 0.5);
                    }
                }
            }
            if *subject != ME {
                let known = store::facts(
                    conn,
                    &format!(
                        "facts f WHERE f.subject = ?1{when} ORDER BY f.source DESC, f.began DESC LIMIT 30"
                    ),
                    [subject],
                )?;
                rank.list(known, 1.0);
            }
        }
        if let Some(query) = query(conn, "words", &it.words)? {
            let said = store::facts(
                conn,
                &format!(
                    "words w JOIN facts f ON f.id = w.rowid WHERE w.words MATCH ?1{when} ORDER BY w.rank LIMIT ?2"
                ),
                rusqlite::params![query, (ask.limit * 4).max(20)],
            )?;
            rank.list(said, 2.0);
        }
        if let Some(w) = window {
            let (start, end) = (w.start.cast_signed(), w.end.cast_signed());
            let then = store::facts(
                conn,
                "facts f WHERE f.began BETWEEN ?1 AND ?2 ORDER BY f.began DESC LIMIT ?3",
                rusqlite::params![start, end, ask.limit * 2],
            )?;
            rank.list(then, 1.5);
        }

        let led = std::mem::take(&mut rank.led);
        let facts = rank.best(conn, &it, &led, ask.limit);
        let missing = self.unknown(&it, &facts)?;
        let mut hits = Vec::with_capacity(facts.len());
        for fact in facts {
            let way = led.get(&fact.row).or_else(|| it.by.get(&fact.subject));
            hits.push(hit(conn, fact, way.map_or(&[][..], Vec::as_slice))?);
        }
        Ok(Found {
            hits,
            unclear: it.unclear,
            missing,
            ways: Vec::new(),
        })
    }

    /// Whoever the request looks for by what is known of them.
    fn sought(&self, it: &Reading, when: &str, limit: usize) -> Sql<Option<Found>> {
        let Some(found) = seek::seek(&self.conn, it, when, limit)? else {
            return Ok(None);
        };
        Ok(Some(Found {
            hits: found
                .into_iter()
                .map(|(fact, via)| hit(&self.conn, fact, &via))
                .collect::<Sql<_>>()?,
            unclear: it.unclear.clone(),
            ..Found::default()
        }))
    }

    /// How two are connected, as the facts between them.
    fn joined(&self, a: i64, b: i64, it: &Reading, when: &str, limit: usize) -> Sql<Found> {
        let ways = links::between(&self.conn, a, b, it.common, when)?;
        let mut hits: Vec<Hit> = Vec::new();
        for fact in ways.iter().flatten() {
            if hits.len() < limit && !hits.iter().any(|h| h.id == fact.id) {
                hits.push(hit(&self.conn, fact.clone(), &[])?);
            }
        }
        Ok(Found {
            hits,
            unclear: it.unclear.clone(),
            missing: None,
            ways: ways
                .into_iter()
                .map(|way| way.into_iter().map(|f| f.text).collect())
                .collect(),
        })
    }

    /// What else memory holds that meets a fact at its far end: who else works there, who else likes that. For
    /// noticing, when something new is learned. Nothing when many do.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn beside(&self, id: &str) -> Sql<Vec<Hit>> {
        let Some(fact) = store::by_id(&self.conn, id)? else {
            return Ok(Vec::new());
        };
        links::beside(&self.conn, &fact)?
            .into_iter()
            .map(|other| hit(&self.conn, other, &[]))
            .collect()
    }

    /// Notes a question. That is a write, and an answer does not wait or fail for it: it comes up again.
    fn note(&self, work: impl FnOnce(&Connection) -> Sql<Option<String>>) -> Sql<Option<String>> {
        self.conn
            .busy_timeout(std::time::Duration::from_millis(20))?;
        let ask = self.change(work);
        self.conn.busy_timeout(store::PATIENCE)?;
        Ok(ask.unwrap_or_default())
    }

    /// The question to ask when the request plainly wants one thing of one person and nothing found says it.
    fn unknown(&self, it: &Reading, facts: &[Fact]) -> Sql<Option<String>> {
        if let Some(lost) = it.lost.as_ref() {
            if !facts.is_empty() || !it.asks() {
                return Ok(None);
            }
            return self.note(|conn| match lost {
                Lost::Tie(whose, label) => gaps::missing_tie(conn, *whose, label),
                Lost::Slot(whose, slot) => gaps::missing(conn, *whose, slot),
            });
        }
        let ([subject], [slot], true) = (&it.subjects[..], &it.slots[..], it.plain) else {
            return Ok(None);
        };
        let known = facts.iter().any(|f| {
            f.subject == *subject
                && (f.slot.as_deref() == Some(slot.name)
                    || words(&f.text).iter().any(|w| slot.cue(w)))
        });
        if known || it.past || !slot.worth_asking() {
            return Ok(None);
        }
        // Nobody rings a project up.
        let kind = people::kind(&self.conn, *subject)?;
        if !["person", "me", "pet"].contains(&kind.as_str()) {
            return Ok(None);
        }
        self.note(|conn| gaps::missing(conn, *subject, slot))
    }

    /// Who goes by `name`: their ids, each with what sets them apart.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn who(&self, name: &str) -> Sql<Vec<(String, String)>> {
        people::called(&self.conn, &people::norm(name))?
            .into_iter()
            .map(|id| {
                Ok((
                    people::uid(&self.conn, id)?,
                    people::known_as(&self.conn, id)?,
                ))
            })
            .collect()
    }

    /// The facts told last.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn latest(&self, limit: usize) -> Sql<Vec<Hit>> {
        store::facts(
            &self.conn,
            "facts f WHERE f.ended IS NULL ORDER BY f.learned DESC LIMIT ?1",
            [i64::try_from(limit).unwrap_or(i64::MAX)],
        )?
        .into_iter()
        .map(|fact| hit(&self.conn, fact, &[]))
        .collect()
    }

    /// How a fact was filed, for whoever saved it to check: "Rahul: relationship = husband, of Priya".
    ///
    /// # Errors
    /// The file could not be read.
    pub fn filed(&self, id: &str) -> Sql<Option<String>> {
        let Some(fact) = store::by_id(&self.conn, id)? else {
            return Ok(None);
        };
        let who = people::known_as(&self.conn, fact.subject)?;
        let Some(slot) = fact.slot else {
            return Ok(Some(format!("{who}: \"{}\"", fact.text)));
        };
        let of = match (slot.as_str(), fact.object) {
            ("relationship", Some(ME)) => ", of the user".to_owned(),
            ("relationship", Some(to)) => format!(", of {}", people::known_as(&self.conn, to)?),
            _ => String::new(),
        };
        Ok(Some(format!("{who}: {slot} = {}{of}", fact.shown)))
    }

    /// How many facts are true now.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn count(&self) -> Sql<i64> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM facts WHERE ended IS NULL", [], |r| {
                r.get(0)
            })
            .optional()?
            .unwrap_or_default())
    }
}

/// Lists merged by place, as reciprocal rank fusion does, each with its own weight.
#[derive(Default)]
struct Rank {
    all: HashMap<i64, (f64, Fact)>,
    /// How facts found by a step were come to, by their row.
    led: HashMap<i64, Proof>,
}

impl Rank {
    fn list(&mut self, facts: impl IntoIterator<Item = Fact>, weight: f64) {
        for (place, fact) in facts.into_iter().enumerate() {
            let score = weight / (10.0 + f64::from(u32::try_from(place).unwrap_or(u32::MAX)));
            self.all.entry(fact.row).or_insert((0.0, fact)).0 += score;
        }
    }

    fn led(&mut self, facts: impl IntoIterator<Item = Fact>, way: &[Fact], weight: f64) {
        let facts: Vec<Fact> = facts.into_iter().collect();
        for fact in &facts {
            self.led.entry(fact.row).or_insert_with(|| way.to_vec());
        }
        self.list(facts, weight);
    }

    fn best(
        self,
        conn: &Connection,
        it: &Reading,
        led: &HashMap<i64, Proof>,
        limit: usize,
    ) -> Vec<Fact> {
        let mut all: Vec<(f64, Fact)> = self
            .all
            .into_values()
            .filter(|(_, f)| {
                !it.not.contains(&f.subject)
                    && !f.object.is_some_and(|of| it.not.contains(&of))
                    && (led.contains_key(&f.row) || !it.of_another(conn, f))
                    && (!it.plain
                        || it.subjects.contains(&f.subject)
                        || it.lost.is_some()
                        || led.contains_key(&f.row))
                    && it.may(conn, f)
            })
            .map(|(score, f)| {
                let sure = if f.source == Source::Inferred {
                    0.8
                } else {
                    1.0
                };
                let over = match (f.ended.is_some(), it.past) {
                    (true, false) => 0.5,
                    (false, true) => 0.8,
                    _ => 1.0,
                };
                (score * sure * over, f)
            })
            .collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.began.cmp(&a.1.began)));
        all.truncate(limit);
        all.into_iter().map(|(_, f)| f).collect()
    }
}
