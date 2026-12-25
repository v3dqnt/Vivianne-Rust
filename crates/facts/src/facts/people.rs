//! Who a fact is about. Two people may share a name, so a name finds candidates and never decides alone.

use rusqlite::{Connection, OptionalExtension, params};

use super::slots::{self, Holds};
use super::store::{ME, Sql, drop_entity, tick};

/// A sign that belongs to the letter before it. Rust does not count the Indic virama as part of a word, which would
/// split प्रिया in two.
fn mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{900}'..='\u{963}' | '\u{966}'..='\u{dff}' | '\u{200c}' | '\u{200d}')
}

/// Too common to tell anything by.
pub(super) const COMMON: &[&str] = &[
    "a", "about", "am", "an", "and", "any", "are", "as", "at", "be", "been", "but", "by", "can",
    "could", "did", "do", "does", "for", "from", "had", "has", "have", "he", "her", "him", "his",
    "how", "i", "if", "in", "into", "is", "it", "its", "me", "mine", "my", "of", "on", "or", "our",
    "she", "should", "so", "some", "tell", "than", "that", "the", "their", "them", "then", "there",
    "these", "they", "this", "to", "us", "was", "we", "were", "what", "when", "where", "which",
    "who", "why", "will", "with", "would", "you", "your",
];

/// Lower-case words, without punctuation or a possessive `'s`.
pub(super) fn words(text: &str) -> Vec<String> {
    owning(text).0
}

/// The words of `text`, and for each whether it had a possessive `'s`.
pub(super) fn owning(text: &str) -> (Vec<String>, Vec<bool>) {
    let (mut words, mut owns) = (Vec::new(), Vec::new());
    for chunk in text.to_lowercase().split_whitespace() {
        let chunk = chunk.trim_matches(|c: char| !(c.is_alphanumeric() || mark(c)));
        let bare = chunk
            .strip_suffix("'s")
            .or_else(|| chunk.strip_suffix("\u{2019}s"));
        words.extend(
            bare.unwrap_or(chunk)
                .split(|c: char| !(c.is_alphanumeric() || mark(c) || c == '\'' || c == '\u{2019}'))
                .map(|w| w.trim_matches(['\'', '\u{2019}']).to_owned())
                .filter(|w| !w.is_empty()),
        );
        owns.resize(words.len(), false);
        if let (Some(_), Some(last)) = (bare, owns.last_mut()) {
            *last = true;
        }
    }
    (words, owns)
}

/// Two words for one relation, as one: a boss is a manager.
pub(crate) fn kin(word: &str) -> &str {
    match word {
        "boss" | "supervisor" => "manager",
        "mom" | "mum" | "mama" | "mommy" => "mother",
        "dad" | "papa" | "daddy" => "father",
        "coworker" | "teammate" => "colleague",
        "flatmate" => "roommate",
        "neighbor" => "neighbour",
        "sis" => "sister",
        "bro" => "brother",
        _ => word,
    }
}

/// Who someone is, for comparing.
pub(super) fn relation(text: &str) -> String {
    let words = words(text);
    words.iter().map(|w| kin(w)).collect::<Vec<_>>().join(" ")
}

/// The words of a description that tell anything.
pub(super) fn telling(hint: &str) -> Vec<String> {
    let mut hint = words(hint);
    hint.retain(|w| !COMMON.contains(&w.as_str()));
    hint.iter().map(|w| kin(w).to_owned()).collect()
}

pub(super) fn norm(text: &str) -> String {
    words(text).join(" ")
}

/// Everyone who goes by `name`.
pub(super) fn called(conn: &Connection, name: &str) -> Sql<Vec<i64>> {
    conn.prepare_cached("SELECT entity FROM names WHERE norm = ?1 ORDER BY entity")?
        .query_map([name], |r| r.get(0))?
        .collect()
}

/// Those of `ids` that are people, or with `false` those that are not. A person called Paris is not the city.
pub(super) fn people(conn: &Connection, ids: Vec<i64>, people: bool) -> Sql<Vec<i64>> {
    let mut kept = Vec::with_capacity(ids.len());
    for id in ids {
        if is_person(conn, id)? == people {
            kept.push(id);
        }
    }
    Ok(kept)
}

pub(super) fn is_person(conn: &Connection, id: i64) -> Sql<bool> {
    conn.prepare_cached("SELECT kind IN ('person', 'me') FROM entities WHERE id = ?1")?
        .query_row([id], |r| r.get(0))
}

/// Whether one thing may have been called both kinds. A dog called Apple is not the company, nor a person called Paris
/// the city; but a college is as easily a place, and a "thing" may be anything that is not a person.
pub(super) fn one_sort(a: &str, b: &str) -> bool {
    let sort = |kind: &str| match kind {
        "person" | "me" => 1,
        "pet" => 2,
        "project" => 3,
        "company" | "school" | "place" => 4,
        _ => 0,
    };
    let (a, b) = (sort(a), sort(b));
    a == b || (a == 0 && b != 1) || (b == 0 && a != 1)
}

pub(super) fn kind(conn: &Connection, id: i64) -> Sql<String> {
    conn.prepare_cached("SELECT kind FROM entities WHERE id = ?1")?
        .query_row([id], |r| r.get(0))
}

/// The company, school or place a value names, made known if it is not yet. `None` when it is no name ("home"), or
/// when it is the name of two.
pub(super) fn named(conn: &Connection, value: &str, kind: &str) -> Sql<Option<i64>> {
    // "Pune, India" is Pune.
    let value = value.split(',').next().unwrap_or_default().trim();
    let known = norm(value);
    if known.is_empty() || value.split_whitespace().count() > 4 {
        return Ok(None);
    }
    let mut ids = Vec::new();
    for id in called(conn, &known)? {
        // Nobody works at a dog.
        if one_sort(kind, &self::kind(conn, id)?) {
            ids.push(id);
        }
    }
    Ok(match ids[..] {
        [id] => Some(id),
        [] if value.starts_with(|c: char| c.is_alphabetic() && !c.is_lowercase()) => {
            Some(add(conn, value, kind)?)
        }
        _ => None,
    })
}

pub(super) fn add(conn: &Connection, name: &str, kind: &str) -> Sql<i64> {
    let kind = if kind.is_empty() { "person" } else { kind };
    let rev = tick(conn)?;
    conn.execute(
        "INSERT INTO entities (uid, kind, name, rev) VALUES (?1, ?2, ?3, ?4)",
        params![
            super::ids::id(&["who", kind, name.trim()]),
            kind,
            name.trim(),
            rev
        ],
    )?;
    let id = conn.last_insert_rowid();
    also_called(conn, id, name, kind)?;
    Ok(id)
}

/// `uid` is another id of the entity.
pub(super) fn also_known(conn: &Connection, uid: &str, id: i64) -> Sql<()> {
    conn.execute(
        "INSERT OR REPLACE INTO aliases VALUES (?1, ?2)",
        params![uid, id],
    )?;
    Ok(())
}

/// Files `name` under the entity; a person answers to their first name too.
pub(super) fn also_called(conn: &Connection, id: i64, name: &str, kind: &str) -> Sql<()> {
    let full = norm(name);
    let first = full.split(' ').next().filter(|_| kind == "person");
    for name in [Some(full.as_str()), first].into_iter().flatten() {
        conn.execute(
            "INSERT OR IGNORE INTO names VALUES (?1, ?2)",
            params![name, id],
        )?;
    }
    Ok(())
}

pub(super) fn uid(conn: &Connection, id: i64) -> Sql<String> {
    conn.prepare_cached("SELECT uid FROM entities WHERE id = ?1")?
        .query_row([id], |r| r.get(0))
}

pub(super) fn from_uid(conn: &Connection, uid: &str) -> Sql<Option<i64>> {
    // Two who turned out to be one, here or on another device, still answer to both ids.
    conn.prepare_cached(
        "SELECT id FROM entities WHERE uid = ?1 UNION ALL SELECT entity FROM aliases WHERE uid = ?1 LIMIT 1",
    )?
        .query_row([uid], |r| r.get(0))
        .optional()
}

pub(super) fn name(conn: &Connection, id: i64) -> Sql<String> {
    conn.prepare_cached("SELECT name FROM entities WHERE id = ?1")?
        .query_row([id], |r| r.get(0))
}

/// What sets the entity apart: who they are to the person, else to someone else, else where they work or live.
pub(super) fn apart(conn: &Connection, id: i64) -> Sql<Option<String>> {
    let found: Option<(String, String, Option<String>)> = conn
        .prepare_cached(
            "SELECT f.slot, f.shown, CASE WHEN f.object <> 1 THEN e.name END
             FROM facts f LEFT JOIN entities e ON e.id = f.object
             WHERE f.subject = ?1 AND f.ended IS NULL AND f.private = 0
               AND f.slot IN ('relationship', 'works_at', 'lives_in')
             ORDER BY f.slot = 'relationship' DESC, f.object = 1 DESC, f.slot = 'works_at' DESC LIMIT 1",
        )?
        .query_row([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    Ok(
        found.map(|(slot, value, whose)| match (slot.as_str(), whose) {
            ("relationship", Some(whose)) => format!("{whose}'s {value}"),
            ("relationship", None) => format!("your {value}"),
            ("works_at", _) => format!("at {value}"),
            _ => format!("in {value}"),
        }),
    )
}

/// "Priya (your sister)", or the name alone.
pub(super) fn known_as(conn: &Connection, id: i64) -> Sql<String> {
    let name = name(conn, id)?;
    Ok(match apart(conn, id)? {
        Some(apart) if id != ME => format!("{name} ({apart})"),
        _ => name,
    })
}

/// Those of `ids` that `hint` ("my sister", "from Acme") describes: a live fact of theirs says one of its words.
pub(super) fn described(conn: &Connection, ids: &[i64], hint: &str) -> Sql<Vec<i64>> {
    let hint = telling(hint);
    let mut told = conn.prepare_cached(
        "SELECT value FROM facts WHERE subject = ?1 AND ended IS NULL
           AND (slot IN ('works_at', 'lives_in', 'job_title', 'full_name') OR (slot = 'relationship' AND object = 1))",
    )?;
    let mut fits = Vec::new();
    for id in ids {
        let values: Vec<String> = told.query_map([id], |r| r.get(0))?.collect::<Sql<_>>()?;
        if values
            .iter()
            .flat_map(|v| telling(v))
            .any(|v| hint.contains(&v))
        {
            fits.push(*id);
        }
    }
    Ok(fits)
}

/// Those of `ids` the person has spoken of. What was only read about does not make their own words unclear.
pub(super) fn spoken_of(conn: &Connection, ids: &[i64]) -> Sql<Vec<i64>> {
    let mut said = conn.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM facts WHERE subject = ?1 AND source = 3 AND ended IS NULL)",
    )?;
    let mut spoken = Vec::new();
    for id in ids {
        if said.query_row([id], |r| r.get(0))? {
            spoken.push(*id);
        }
    }
    Ok(spoken)
}

/// The two turned out to be one: everything known of `from` is `into`'s.
pub(super) fn join(conn: &Connection, from: i64, into: i64) -> Sql<()> {
    let rev = tick(conn)?;
    conn.execute(
        "INSERT OR IGNORE INTO names SELECT norm, ?2 FROM names WHERE entity = ?1",
        [from, into],
    )?;
    conn.execute(
        "UPDATE facts SET subject = ?2, rev = ?3 WHERE subject = ?1",
        [from, into, rev],
    )?;
    conn.execute(
        "UPDATE facts SET object = ?2, rev = ?3 WHERE object = ?1",
        [from, into, rev],
    )?;
    let was = uid(conn, from)?;
    conn.execute(
        "UPDATE aliases SET entity = ?2 WHERE entity = ?1",
        [from, into],
    )?;
    drop_entity(conn, from)?;
    also_known(conn, &was, into)?;
    // Joined, they may hold two values where only one can be true now: the later one stands.
    let mut held = conn.prepare(
        "SELECT uid, slot, began FROM facts WHERE subject = ?1 AND ended IS NULL AND slot IS NOT NULL
         ORDER BY slot, source DESC, learned DESC, id DESC",
    )?;
    let rows: Vec<(String, String, i64)> = held
        .query_map([into], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Sql<_>>()?;
    let mut stands: Option<&(String, String, i64)> = None;
    for row in &rows {
        match stands {
            Some(top) if top.1 == row.1 => match slots::find(&row.1).map(|s| s.holds) {
                Some(Holds::One | Holds::OnePerThing) => {
                    super::store::close(conn, &row.0, top.2.max(row.2), &top.0)?;
                }
                Some(Holds::Fixed) => super::gaps::either(conn, &top.0, &row.0)?,
                _ => {}
            },
            _ => stands = Some(row),
        }
    }
    Ok(())
}
