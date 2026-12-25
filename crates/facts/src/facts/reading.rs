//! What a request asks for: about whom, which slot, and whether it means to find someone or to connect two. Names and
//! "my sister" lead to people, and "my sister's husband's company" is followed one step at a time. A step that is not
//! known ends the reading there: what is asked is not answered with whoever came before it.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use super::asked::{GOING, Lost, Reading};
use super::links::{self, Proof};
use super::people::{self, COMMON, owning};
use super::slots;
use super::store::{self, ME, Sql};
use super::ties;
use super::whose::{someone, which};

/// Words that ask for what used to be true.
const PAST: &[&str] = &[
    "before",
    "previously",
    "former",
    "formerly",
    "used",
    "earlier",
    "old",
    "past",
    "last",
];

const QUESTION: &[&str] = &[
    "what", "when", "where", "which", "who", "whose", "is", "does", "do", "did", "are",
];

/// Words that ask for people or things not named.
const SEEKS: &[&str] = &[
    "who",
    "whose",
    "anyone",
    "anybody",
    "someone",
    "somebody",
    "everyone",
    "everybody",
    "people",
];

/// Words that ask how two are connected, and all else such a question is made of.
const JOINS: &[&str] = &[
    "connected",
    "connects",
    "connection",
    "connections",
    "related",
    "each",
];
const BESIDE: &[&str] = &["between", "other", "know", "both", "share"];

/// What people own in requests typed without an apostrophe: "my sisters birthday".
const OWNED: &[&str] = &[
    "birthday",
    "number",
    "phone",
    "mobile",
    "email",
    "address",
    "city",
    "job",
    "title",
    "occupation",
    "surname",
    "diet",
    "hometown",
    "house",
    "place",
    "name",
];

/// Words after someone's name that name a step to what one of their facts leads to.
const STEPS: &[(&str, &str)] = &[
    ("company", "works_at"),
    ("employer", "works_at"),
    ("workplace", "works_at"),
    ("office", "works_at"),
    ("school", "studied_at"),
    ("college", "studied_at"),
    ("university", "studied_at"),
    ("city", "lives_in"),
    ("hometown", "grew_up_in"),
];

/// Puts back the apostrophes that were left out: "my sisters husbands birthday".
fn apostrophes(conn: &Connection, words: &mut [String], owns: &mut [bool]) -> Sql<()> {
    let tie = |w: &str| ties::known(&people::relation(w));
    for i in 0..words.len().saturating_sub(1) {
        let next = words[i + 1].as_str();
        let owned = OWNED.contains(&next)
            || STEPS.iter().any(|(w, _)| *w == next)
            || tie(next)
            || next.strip_suffix('s').is_some_and(tie);
        let Some(one) = words[i].strip_suffix('s').filter(|_| owned && !owns[i]) else {
            continue;
        };
        let name = !tie(one)
            && people::called(conn, &words[i])?.is_empty()
            && !people::called(conn, one)?.is_empty();
        if tie(one) || name {
            words[i].pop();
            owns[i] = true;
        }
    }
    Ok(())
}

/// A stretch of the request that means someone or something.
struct Span {
    from: usize,
    to: usize,
    ids: Vec<i64>,
}

struct Reader<'a> {
    conn: &'a Connection,
    when: &'a str,
    owns: Vec<bool>,
    it: Reading,
}

pub(super) fn read(conn: &Connection, request: &str, when: &str) -> Sql<Reading> {
    let (mut words, mut owns) = owning(request);
    apostrophes(conn, &mut words, &mut owns)?;
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let count = words.len();
    let first = words.first().map(String::as_str).unwrap_or_default();
    let cued = words
        .get(1)
        .is_some_and(|w| !slots::asked(std::slice::from_ref(w)).is_empty());
    let (past, seeks) = (has(PAST), has(SEEKS) || (first == "which" && !cued));
    let common = has(&["common"]) || (first == "what" && has(&["share"]));
    let joins = (has(JOINS) || common) && (first == "how" || QUESTION.contains(&first));
    let it = Reading {
        used: vec![false; count],
        subjects: Vec::new(),
        topics: Vec::new(),
        by: HashMap::new(),
        not: HashSet::new(),
        among: Vec::new(),
        slots: Vec::new(),
        unclear: None,
        lost: None,
        past,
        plain: false,
        seeks,
        joins: None,
        common,
        words,
    };
    let mut reader = Reader {
        conn,
        when,
        owns,
        it,
    };
    let mut spans = reader.names()?;
    spans.sort_by_key(|s| s.from);
    for span in spans {
        reader.follow(span)?;
    }
    reader.mine()?;
    reader.settle(joins)
}

impl Reader<'_> {
    fn text(&self, from: usize, to: usize) -> String {
        self.it.words[from..to].join(" ")
    }

    fn free(&self, from: usize, to: usize) -> bool {
        !self.it.used[from..to].iter().any(|u| *u)
    }

    /// Who is the `label` of any of `whose`. For the past, whoever was, when nobody is.
    fn tied(&self, whose: &[i64], label: &str) -> Sql<Vec<(i64, Proof)>> {
        let mut found = Vec::new();
        for id in whose {
            let mut now = links::tied_to(self.conn, *id, label, self.when)?;
            if now.is_empty() && self.it.past {
                now = links::tied_to(self.conn, *id, label, "")?;
            }
            for (to, step) in now {
                let before = self.it.by.get(id).cloned().unwrap_or_default();
                found.push((to, [before, step].concat()));
            }
        }
        Ok(found)
    }

    fn names(&mut self) -> Sql<Vec<Span>> {
        let count = self.it.words.len();
        let mut spans = Vec::new();
        // Longer names first, so "Priya Sharma" is not also read as "Priya".
        for size in (1..=3usize).rev() {
            for at in 0..(count + 1).saturating_sub(size) {
                let end = at + size;
                // A name does not run on past what it owns: "Priya's birthday".
                if !self.free(at, end)
                    || self.owns[at..end - 1].iter().any(|o| *o)
                    || (size == 1 && COMMON.contains(&self.it.words[at].as_str()))
                {
                    continue;
                }
                let name = self.text(at, end);
                let my = at > 0 && self.it.words[at - 1] == "my";
                let mut ids = people::called(self.conn, &name)?;
                let mut from = at;
                if ids.is_empty() {
                    if self.group(&name, my, at) {
                        self.it.used[at..end].fill(true);
                        continue;
                    }
                    // "My manager Priya" is Priya, whom the rest of the request tells apart.
                    let named = end < count
                        && !self.owns[end - 1]
                        && !COMMON.contains(&self.it.words[end].as_str())
                        && !people::called(self.conn, &self.it.words[end])?.is_empty();
                    if !my || named {
                        continue;
                    }
                    let tied = self.tied(&[ME], &name)?;
                    if tied.is_empty() {
                        if ties::known(&people::relation(&name)) {
                            self.it.lost = Some(Lost::Tie(ME, name));
                            self.it.used[at - 1..end].fill(true);
                        }
                        continue;
                    }
                    from = at - 1;
                    for (id, proof) in tied {
                        ids.push(id);
                        self.it.by.insert(id, proof);
                    }
                }
                self.it.used[from..end].fill(true);
                ids = self.apart(ids, at, end)?;
                if !ids.is_empty() {
                    spans.push(Span { from, to: end, ids });
                }
            }
        }
        Ok(spans)
    }

    /// "Which of my friends", "who among my colleagues": a group to look among, not one person.
    fn group(&mut self, name: &str, my: bool, at: usize) -> bool {
        if !self.it.seeks || !(my || at == 1) {
            return false;
        }
        let one = name.strip_suffix('s').unwrap_or(name);
        // "Who is my manager" asks who that is.
        if (one == name && at != 1) || !ties::known(&people::relation(one)) {
            return false;
        }
        match self.tied(&[ME], one) {
            Ok(found) if !found.is_empty() => {
                self.it.among.push(found);
                if my {
                    self.it.used[at - 1] = true;
                }
                true
            }
            _ => false,
        }
    }

    /// Of several who share a name, those the rest of the request describes.
    fn apart(&mut self, ids: Vec<i64>, at: usize, end: usize) -> Sql<Vec<i64>> {
        let conn = self.conn;
        let mut ids = ids;
        if ids.len() > 1 {
            // "In Paris" is the city; Paris on its own is the person.
            let word = |back: usize| {
                at.checked_sub(back)
                    .map_or("", |i| self.it.words[i].as_str())
            };
            // "A trip to Jordan" is the country, "a mail to Jordan" the manager, and so is "Jordan's house".
            let bound = ["in", "near"].contains(&word(1))
                || ["to", "from"].contains(&word(1)) && GOING.contains(&word(2));
            let place = !self.owns[end - 1] && (bound || ["at", "visit"].contains(&word(1)));
            let kind = people::people(conn, ids.clone(), !place)?;
            if !kind.is_empty() {
                // Left out for good only when the words leave no doubt.
                if place && bound {
                    self.it
                        .not
                        .extend(ids.iter().filter(|id| !kind.contains(id)));
                }
                ids = kind;
            }
        }
        // Only a thing has an office.
        if ids.len() > 1
            && slots::asked(&self.it.words)
                .iter()
                .any(|s| s.name == "located_in")
        {
            let mut things = Vec::new();
            for id in &ids {
                if ["company", "school", "place"].contains(&people::kind(conn, *id)?.as_str()) {
                    things.push(*id);
                }
            }
            if !things.is_empty() {
                self.it
                    .not
                    .extend(ids.iter().filter(|id| !things.contains(id)));
                ids = things;
            }
        }
        if ids.len() > 1 {
            let rest: Vec<&str> = (0..self.it.words.len())
                .filter(|i| !(at..end).contains(i) && !COMMON.contains(&self.it.words[*i].as_str()))
                .map(|i| self.it.words[i].as_str())
                .collect();
            let fits = people::described(conn, &ids, &rest.join(" "))?;
            if fits.is_empty() || fits.len() == ids.len() {
                self.it.unclear = Some(which(conn, &people::name(conn, ids[0])?, &ids)?);
            } else {
                self.it
                    .not
                    .extend(ids.iter().filter(|id| !fits.contains(id)));
                ids = fits;
            }
        }
        // "My manager Priya", when the one Priya known is a sister.
        let is = at.checked_sub(1).map(|i| self.it.words[i].clone());
        if let (Some(is), [id]) = (is.filter(|w| ties::known(&people::relation(w))), &ids[..])
            && at > 1
            && self.it.words[at - 2] == "my"
            && people::is_person(conn, *id)?
        {
            if someone(conn, *id, ME)? && people::described(conn, &ids, &is)?.is_empty() {
                self.it.unclear = Some(format!(
                    "I know {}. Is your {is} another {}?",
                    people::known_as(conn, *id)?,
                    people::name(conn, *id)?
                ));
                self.it.not.insert(*id);
                return Ok(Vec::new());
            }
            self.it.used[at - 2..at].fill(true);
        }
        Ok(ids)
    }

    /// Goes on from someone to who or what the words around them lead to.
    fn follow(&mut self, mut span: Span) -> Sql<()> {
        let count = self.it.words.len();
        // "Priya's husband's company".
        while self.owns[span.to - 1] && span.to < count {
            let Some((end, ids)) = self.step(&span.ids, span.to, count)? else {
                break;
            };
            span.to = end;
            span.ids = ids;
            if self.it.lost.is_some() {
                return Ok(());
            }
        }
        // "The husband of my sister".
        while span.from >= 2 && self.it.words[span.from - 1] == "of" {
            let last = span.from - 1;
            let mut found = None;
            for size in (1..=3usize.min(last)).rev() {
                let from = last - size;
                let label = self.text(from, last);
                if self.free(from, last) && ties::known(&people::relation(&label)) {
                    found = Some((from, label));
                    break;
                }
            }
            let Some((from, label)) = found else { break };
            self.it.used[from..last].fill(true);
            let ids = self.go(&span.ids, &label)?;
            if ids.is_empty() {
                self.it.lost = Some(Lost::Tie(span.ids[0], label));
                return Ok(());
            }
            span = Span {
                from,
                to: span.to,
                ids,
            };
        }
        if span.ids.len() > 1 && self.it.unclear.is_none() {
            let name = people::name(self.conn, span.ids[0])?;
            self.it.unclear = Some(which(self.conn, &name, &span.ids)?);
        }
        self.it.subjects.extend(span.ids);
        Ok(())
    }

    /// Everyone tied to `whose`, with the way there noted.
    fn go(&mut self, whose: &[i64], label: &str) -> Sql<Vec<i64>> {
        let found = self.tied(whose, label)?;
        let mut ids = Vec::new();
        for (id, proof) in found {
            if !ids.contains(&id) {
                ids.push(id);
                self.it.by.insert(id, proof);
            }
        }
        Ok(ids)
    }

    /// One step from `whose` by the words at `at`: where the step ends, and who is there.
    fn step(&mut self, whose: &[i64], at: usize, count: usize) -> Sql<Option<(usize, Vec<i64>)>> {
        for size in (1..=3usize.min(count - at)).rev() {
            let end = at + size;
            if !self.free(at, end) || self.owns[at..end - 1].iter().any(|o| *o) {
                continue;
            }
            let label = self.text(at, end);
            let ids = self.go(whose, &label)?;
            if ids.is_empty() && !ties::known(&people::relation(&label)) {
                continue;
            }
            self.it.used[at..end].fill(true);
            if ids.is_empty() {
                self.it.lost = Some(Lost::Tie(whose[0], label));
            }
            return Ok(Some((end, ids)));
        }
        // "My sister's company" may be what is asked. It is a step only when something more is.
        let noun = self.it.words[at].as_str();
        let Some((_, slot)) = STEPS.iter().find(|(word, _)| *word == noun) else {
            return Ok(None);
        };
        let rest: Vec<String> = (0..count)
            .filter(|i| *i != at && !self.it.used[*i])
            .map(|i| self.it.words[i].clone())
            .collect();
        let more = slots::asked(&rest).iter().any(|s| s.name != "relationship");
        if !(self.owns[at] || more) {
            return Ok(None);
        }
        let mut ids = Vec::new();
        for id in whose {
            let facts = store::facts(
                self.conn,
                &format!(
                    "facts f WHERE f.subject = ?1 AND f.slot = ?2 AND f.object IS NOT NULL{} LIMIT 5",
                    self.when
                ),
                rusqlite::params![id, slot],
            )?;
            for fact in facts {
                let Some(to) = fact.object else { continue };
                let mut proof = self.it.by.get(id).cloned().unwrap_or_default();
                proof.push(fact);
                self.it.by.insert(to, proof);
                ids.push(to);
            }
        }
        self.it.used[at] = true;
        if ids.is_empty()
            && let Some(slot) = slots::find(slot)
        {
            self.it.lost = Some(Lost::Slot(whose[0], slot));
        }
        Ok(Some((at + 1, ids)))
    }

    /// "My company's city": the steps that start at the person.
    fn mine(&mut self) -> Sql<()> {
        let count = self.it.words.len();
        for at in 1..count {
            if self.it.lost.is_some() || self.it.used[at - 1] || self.it.words[at - 1] != "my" {
                continue;
            }
            if !STEPS.iter().any(|(word, _)| *word == self.it.words[at]) || self.it.used[at] {
                continue;
            }
            if let Some((to, ids)) = self.step(&[ME], at, count)?
                && !ids.is_empty()
            {
                self.it.used[at - 1] = true;
                self.follow(Span {
                    from: at - 1,
                    to,
                    ids,
                })?;
            }
        }
        Ok(())
    }

    fn settle(self, joins: bool) -> Sql<Reading> {
        let conn = self.conn;
        let mut it = self.it;
        let count = it.words.len();
        let left: Vec<String> = (0..count)
            .filter(|i| !it.used[*i])
            .map(|i| it.words[i].clone())
            .collect();
        it.slots = slots::asked(&left);
        let me = left
            .iter()
            .any(|w| ["i", "me", "my", "mine", "i'm"].contains(&w.as_str()));
        let mut seen = HashSet::new();
        let all: Vec<i64> = std::mem::take(&mut it.subjects)
            .into_iter()
            .filter(|id| seen.insert(*id))
            .collect();
        if joins && it.lost.is_none() {
            let mut ends = all.clone();
            if me && ends.len() == 1 {
                ends.push(ME);
            }
            // Only when that is all it asks: "send the related files to Dev and Priya" does not.
            let all = (0..count).all(|i| {
                let word = it.words[i].as_str();
                it.used[i]
                    || [COMMON, JOINS, BESIDE, &["common"][..]]
                        .iter()
                        .any(|l| l.contains(&word))
            });
            if let ([a, b], true) = (&ends[..], all) {
                it.joins = Some((*a, *b));
            }
        }
        for id in all {
            let kind = people::kind(conn, id)?;
            // A place or company beside "I", or in "who works at Globex", is where to look, not whom it is about.
            let topic = ["place", "company", "school"].contains(&kind.as_str());
            if topic && (me || it.seeks) || it.seeks && !["person", "me"].contains(&kind.as_str()) {
                it.topics.push(id);
            } else {
                it.subjects.push(id);
            }
        }
        // Beside a person, a place is only where.
        if it.subjects.len() > 1 {
            let persons = people::people(conn, it.subjects.clone(), true)?;
            if !persons.is_empty() {
                for id in std::mem::take(&mut it.subjects) {
                    if persons.contains(&id) {
                        it.subjects.push(id);
                    } else {
                        it.topics.push(id);
                    }
                }
            }
        }
        // "Does Priya like my idea" asks about Priya.
        if me && it.subjects.is_empty() && it.lost.is_none() {
            it.subjects.push(ME);
        }
        // A company is somewhere; it does not live there.
        if !it.subjects.is_empty() && people::people(conn, it.subjects.clone(), true)?.is_empty() {
            for slot in &mut it.slots {
                if slot.name == "lives_in"
                    && let Some(place) = slots::find("located_in")
                {
                    *slot = place;
                }
            }
        }
        let understood = (0..count).all(|i| {
            let word = it.words[i].as_str();
            it.used[i]
                || COMMON.contains(&word)
                || !slots::asked(&[word.to_owned()]).is_empty()
                || ["now", "currently"].contains(&word)
        });
        let question = it
            .words
            .first()
            .is_some_and(|w| QUESTION.contains(&w.as_str()));
        it.plain = question
            && understood
            && !it.slots.is_empty()
            && (it.subjects.len() == 1 || it.lost.is_some());
        Ok(it)
    }
}
