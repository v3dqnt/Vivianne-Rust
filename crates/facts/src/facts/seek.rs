//! Finding someone or something by what is known of them: "who do I know in Delhi", "which of my friends there plays
//! chess". Each part of the request leaves a set, and whoever is in all of them is the answer.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};

use super::Fact;
use super::asked::Reading;
use super::links::{self, Proof};
use super::people::{self, COMMON, words};
use super::slots;
use super::store::{self, ME, Sql};

/// Where someone is to be found, when the request does not say in what way.
const THERE: &[&str] = &["lives_in", "works_at", "located_in", "studied_at"];

/// Words that say only that someone is looked for.
const EMPTY: &[&str] = &[
    "know",
    "knows",
    "known",
    "people",
    "person",
    "anyone",
    "anybody",
    "someone",
    "somebody",
    "everyone",
    "everybody",
    "whose",
    "now",
    "currently",
    "among",
    "else",
    "right",
    "days",
    "still",
    "again",
    "please",
    "also",
    "today",
    "moment",
    "actually",
    "really",
    "all",
    "both",
    "one",
    "ones",
    "list",
    "show",
    "find",
    "give",
];

/// No more than this many are looked through for one part.
// ponytail: past this a very common word may miss someone; an index by subject and word would lift it.
const MOST: usize = 5_000;

enum Part {
    /// There, or somewhere inside it.
    There(HashMap<i64, Proof>, Vec<&'static str>),
    Among(HashMap<i64, Proof>),
    Word(String),
}

impl Part {
    fn members(&self, conn: &Connection, when: &str) -> Sql<HashSet<i64>> {
        let mut found = HashSet::new();
        match self {
            Self::There(places, slots) => {
                let mut ask = conn.prepare_cached(&format!(
                    "SELECT f.subject FROM facts f WHERE f.object = ?1 AND f.slot = ?2{when} LIMIT ?3"
                ))?;
                for place in places.keys() {
                    for slot in slots {
                        for id in ask.query_map(params![place, slot, MOST], |r| r.get(0))? {
                            found.insert(id?);
                        }
                    }
                }
            }
            Self::Among(people) => found.extend(people.keys()),
            Self::Word(word) => {
                let mut ask = conn.prepare_cached(&format!(
                    "SELECT f.subject FROM words w JOIN facts f ON f.id = w.rowid
                     WHERE w.words MATCH ?1 AND f.private = 0{when} LIMIT ?2"
                ))?;
                for id in ask.query_map(params![format!("\"{word}\""), MOST], |r| r.get(0))? {
                    found.insert(id?);
                }
            }
        }
        Ok(found)
    }

    /// The fact of `facts`, all one subject's, that puts them here, and how.
    fn why(&self, facts: &[Fact]) -> Option<(Fact, Proof)> {
        match self {
            Self::There(places, slots) => facts.iter().find_map(|f| {
                let way = places.get(&f.object?)?;
                slots
                    .contains(&f.slot.as_deref()?)
                    .then(|| (f.clone(), way.clone()))
            }),
            Self::Among(people) => {
                let mut way = people.get(&facts.first()?.subject)?.clone();
                let last = way.pop()?;
                Some((last, way))
            }
            Self::Word(word) => {
                // As the index sees it, near enough: "climbs" for "climbing".
                let stem: String = word
                    .chars()
                    .take(word.chars().count().clamp(3, 5))
                    .collect();
                facts
                    .iter()
                    .find(|f| words(&f.text).iter().any(|w| w.starts_with(&stem)))
                    .map(|f| (f.clone(), Proof::new()))
            }
        }
    }
}

/// Whoever fits, best shown first: one fact of each, then the rest. `None` when the request looks for nobody. Empty when nobody
/// fits all of it: someone who fits most of it is not an answer.
pub(super) fn seek(
    conn: &Connection,
    it: &Reading,
    when: &str,
    limit: usize,
) -> Sql<Option<Vec<(Fact, Proof)>>> {
    if !it.seeks || it.subjects.iter().any(|id| *id != ME) {
        return Ok(None);
    }
    let mut parts = Vec::new();
    for topic in &it.topics {
        let mut ways: Vec<&'static str> = it
            .slots
            .iter()
            .filter(|s| s.leads_to().is_some())
            .map(|s| s.name)
            .collect();
        if ways.is_empty() {
            ways = THERE.to_vec();
        }
        let places = links::within(conn, *topic, when)?.into_iter().collect();
        parts.push(Part::There(places, ways));
    }
    parts.extend(
        it.among
            .iter()
            .map(|g| Part::Among(g.iter().cloned().collect())),
    );
    if parts.is_empty() {
        return Ok(None);
    }
    let mut kind = it
        .words
        .iter()
        .any(|w| ["who", "anyone", "anybody", "people"].contains(&w.as_str()))
        .then_some("person");
    for (i, word) in it.words.iter().enumerate() {
        let word = word.as_str();
        if it.used[i]
            || COMMON.contains(&word)
            || EMPTY.contains(&word)
            || !slots::asked(&[word.to_owned()]).is_empty()
        {
            continue;
        }
        match word {
            "project" | "projects" => kind = Some("project"),
            "companies" => kind = Some("company"),
            _ => parts.push(Part::Word(word.to_owned())),
        }
    }
    let mut fit: Option<HashSet<i64>> = None;
    for part in &parts {
        let members = part.members(conn, when)?;
        // Nobody is there at all, so this is not that kind of question.
        if fit.as_ref().is_none_or(std::collections::HashSet::is_empty) && members.is_empty() {
            return Ok(None);
        }
        fit = Some(match fit {
            Some(fit) => fit.intersection(&members).copied().collect(),
            None => members,
        });
    }
    let mut fit: Vec<i64> = fit.unwrap_or_default().into_iter().collect();
    fit.retain(|id| *id != ME && !it.topics.contains(id));
    fit.sort_unstable_by(|a, b| b.cmp(a));
    let mut each = Vec::new();
    for id in fit {
        if each.len() >= limit {
            break;
        }
        if kind.is_some_and(|k| people::kind(conn, id).is_ok_and(|is| is != k)) {
            continue;
        }
        let facts = store::facts(
            conn,
            &format!(
                "facts f WHERE f.subject = ?1 AND f.private = 0{when} ORDER BY f.source DESC, f.began DESC LIMIT 200"
            ),
            [id],
        )?;
        each.push(
            parts
                .iter()
                .filter_map(|part| part.why(&facts))
                .collect::<Vec<_>>(),
        );
    }
    let mut found: Vec<(Fact, Proof)> = Vec::new();
    for turn in 0..parts.len() {
        for (fact, way) in each.iter().filter_map(|all| all.get(turn)) {
            if !found.iter().any(|(f, _)| f.row == fact.row) {
                found.push((fact.clone(), way.clone()));
            }
        }
    }
    found.truncate(limit);
    Ok(Some(found))
}
