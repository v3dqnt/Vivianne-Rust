//! That something was forgotten, so that an older copy of it on another device does not bring it back. Only hashes and
//! times are kept, never the words. What the person says again later is kept as anything new is.

use rusqlite::{Connection, OptionalExtension as _, params};
use sha2::{Digest as _, Sha256};

use super::store::Sql;
use super::{About, Fact, Memory, New, Source, people, when};

pub(super) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS unsaid (
    hash TEXT PRIMARY KEY, words INTEGER NOT NULL, at INTEGER NOT NULL
) WITHOUT ROWID;";

/// Stands for everything there was.
const ALL: &str = "*";
/// The longest value looked for inside a note.
const LONGEST: usize = 12;

fn hash(parts: &[&str]) -> String {
    format!("{:x}", Sha256::digest(parts.join("\n").as_bytes()))
}

fn mark(conn: &Connection, hash: &str, words: usize) -> Sql<()> {
    conn.execute(
        "INSERT INTO unsaid VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET at = max(at, excluded.at)",
        params![hash, i64::try_from(words).unwrap_or(0), when::now()],
    )?;
    Ok(())
}

fn since(conn: &Connection, hash: &str, at: i64) -> Sql<bool> {
    conn.prepare_cached("SELECT 1 FROM unsaid WHERE hash = ?1 AND at > ?2")?
        .query_row(params![hash, at], |_| Ok(()))
        .optional()
        .map(|found| found.is_some())
}

fn told(slot: Option<&str>, value: &str, about: &str) -> String {
    let slot = slot.unwrap_or_default();
    hash(&["fact", slot, &people::norm(value), &people::norm(about)])
}

/// Before `fact` is removed.
pub(super) fn forgot(conn: &Connection, fact: &Fact, about: &str) -> Sql<()> {
    mark(conn, &hash(&["text", &people::norm(&fact.text)]), 0)?;
    if fact.slot.is_some() {
        let told = told(fact.slot.as_deref(), &fact.shown, about);
        mark(conn, &told, 0)?;
    }
    words(conn, &fact.shown)
}

/// No note that holds `value` comes back.
pub(super) fn words(conn: &Connection, value: &str) -> Sql<()> {
    let value = people::norm(value);
    let words = value.split_whitespace().count();
    if (1..=LONGEST).contains(&words) {
        mark(conn, &hash(&["words", &value]), words)?;
    }
    Ok(())
}

/// Whether `new`, learned at `at`, was forgotten after that. What the person did not say themselves stays forgotten for
/// good: only their own words bring it back.
pub(super) fn fact(conn: &Connection, new: &New, at: i64) -> Sql<bool> {
    let about = match &new.about {
        About::Named { name, .. } => name.as_str(),
        About::Me => "you",
        About::Known(_) => "",
    };
    if since(conn, ALL, at)? {
        return Ok(true);
    }
    let at = if new.source == Source::Said {
        at
    } else {
        i64::MIN
    };
    Ok(since(conn, &hash(&["text", &people::norm(&new.text)]), at)?
        || since(conn, &told(new.slot.as_deref(), &new.value, about), at)?)
}

/// Whether a note made at `at` holds something forgotten after that.
pub(super) fn note(conn: &Connection, text: &str, at: i64) -> Sql<bool> {
    if since(conn, ALL, at)? {
        return Ok(true);
    }
    let sizes: Vec<i64> = conn
        .prepare_cached("SELECT DISTINCT words FROM unsaid WHERE words > 0 AND at > ?1")?
        .query_map([at], |r| r.get(0))?
        .collect::<Sql<_>>()?;
    let text = people::norm(text);
    let words: Vec<&str> = text.split_whitespace().collect();
    for size in sizes {
        for run in words.windows(usize::try_from(size).unwrap_or(1).max(1)) {
            if since(conn, &hash(&["words", &run.join(" ")]), at)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

impl Memory {
    /// A memory with nothing in it, in place of this one. It still knows which lists of deeds were done, and takes
    /// nothing said before now, so what was erased stays erased.
    ///
    /// # Errors
    /// The memory could not be read.
    pub fn emptied(&self) -> Sql<Self> {
        let empty = Self::fresh()?;
        mark(empty.conn(), ALL, 0)?;
        let mut done = self.conn().prepare("SELECT id, at FROM deeds")?;
        let mut rows = done.query([])?;
        while let Some(row) = rows.next()? {
            let (id, at): (String, i64) = (row.get(0)?, row.get(1)?);
            empty
                .conn()
                .execute("INSERT INTO deeds VALUES (?1, '[]', ?2)", params![id, at])?;
        }
        Ok(empty)
    }
}
