//! What conversations were about: a note for each turn, kept apart from the facts. A note is never a fact and never
//! stands in a prompt; it is found by its words, below the facts, and lasting facts are drawn from it.

use rusqlite::{Connection, params};

use super::people::words;
use super::recall::query;
use super::store::{Sql, wipe_journal};
use super::{Memory, slots, unsaid, when};
use crate::defense;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS notes (
    id INTEGER PRIMARY KEY AUTOINCREMENT, uid TEXT NOT NULL UNIQUE, thread TEXT, asked TEXT NOT NULL,
    text TEXT NOT NULL, at INTEGER NOT NULL, read INTEGER NOT NULL
);
CREATE VIRTUAL TABLE IF NOT EXISTS note_words USING fts5(
    text, content='notes', content_rowid='id', tokenize='porter unicode61 remove_diacritics 2'
);
CREATE TRIGGER IF NOT EXISTS notes_added AFTER INSERT ON notes BEGIN
    INSERT INTO note_words(rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER IF NOT EXISTS notes_gone AFTER DELETE ON notes BEGIN
    INSERT INTO note_words(note_words, rowid, text) VALUES ('delete', old.id, old.text);
END;
INSERT INTO note_words(note_words, rank) VALUES ('secure-delete', 1);
";

/// The oldest go when there are more.
const MOST: i64 = 2_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub(crate) row: i64,
    pub id: String,
    pub thread: Option<String>,
    /// The person's own words in it.
    pub asked: String,
    pub text: String,
    pub at: i64,
}

/// A note to keep.
#[derive(Debug, Clone, Default)]
pub struct NewNote {
    pub id: String,
    pub thread: Option<String>,
    pub asked: String,
    pub text: String,
    /// As [`when::wall`] gives it.
    pub at: i64,
    /// Nothing is left to draw from it.
    pub read: bool,
}

/// Keeps a note with its secrets hidden. Not one that touches on health, belief, politics, sexuality or money: those
/// are kept only when the person asks. Whether it was kept.
pub(super) fn add(conn: &Connection, note: &NewNote) -> Sql<bool> {
    let hide = |text: &str| defense::apply_redaction(text.trim()).text;
    let text = hide(&note.text);
    if text.is_empty() || slots::touchy(&text, "") {
        return Ok(false);
    }
    let whole = format!("{text}\n{}", note.asked);
    if unsaid::note(conn, &whole, note.at - when::wall(0))? {
        return Ok(false);
    }
    let added = conn
        .prepare_cached(
            "INSERT OR IGNORE INTO notes (uid, thread, asked, text, at, read)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6
             WHERE NOT EXISTS (SELECT 1 FROM notes WHERE at >= ?5 - 600000 AND text = ?4)",
        )?
        .execute(params![
            note.id,
            note.thread,
            hide(&note.asked),
            text,
            note.at,
            note.read
        ])?;
    conn.prepare_cached("DELETE FROM notes WHERE id <= (SELECT max(id) FROM notes) - ?1")?
        .execute([MOST])?;
    Ok(added > 0)
}

fn notes(conn: &Connection, tail: &str, values: impl rusqlite::Params) -> Sql<Vec<Note>> {
    conn.prepare_cached(&format!(
        "SELECT n.id, n.uid, n.thread, n.asked, n.text, n.at FROM {tail}"
    ))?
    .query_map(values, |r| {
        Ok(Note {
            row: r.get(0)?,
            id: r.get(1)?,
            thread: r.get(2)?,
            asked: r.get(3)?,
            text: r.get(4)?,
            at: r.get(5)?,
        })
    })?
    .collect()
}

/// Notes that hold every word of what was forgotten go with it. How many.
pub(super) fn scrub(conn: &Connection, gone: &str) -> Sql<usize> {
    let all: Vec<String> = words(gone).iter().map(|w| format!("\"{w}\"")).collect();
    if all.is_empty() {
        return Ok(0);
    }
    conn.execute(
        "DELETE FROM notes WHERE id IN (SELECT rowid FROM note_words WHERE note_words MATCH ?1)",
        [all.join(" AND ")],
    )
}

impl Memory {
    /// # Errors
    /// The file could not be written.
    pub fn note_down(&self, note: &NewNote) -> Sql<bool> {
        self.change(|conn| add(conn, note))
    }

    /// Notes that share a telling word with `request`, best first, leaving out those of `thread`.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn notes_on(&self, request: &str, thread: Option<&str>, limit: usize) -> Sql<Vec<Note>> {
        let Some(query) = query(&self.conn, "note_words", &words(request))? else {
            return Ok(Vec::new());
        };
        notes(
            &self.conn,
            "note_words w JOIN notes n ON n.id = w.rowid
             WHERE w.note_words MATCH ?1 AND (?2 IS NULL OR n.thread IS NOT ?2) ORDER BY w.rank LIMIT ?3",
            params![query, thread, i64::try_from(limit).unwrap_or(i64::MAX)],
        )
    }

    /// The oldest notes no facts were drawn from yet.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn unread(&self, limit: usize) -> Sql<Vec<Note>> {
        notes(
            &self.conn,
            "notes n WHERE n.read = 0 ORDER BY n.id LIMIT ?1",
            [i64::try_from(limit).unwrap_or(i64::MAX)],
        )
    }

    /// Facts were drawn from the notes up to `last`.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn read_to(&self, last: &Note) -> Sql<()> {
        self.conn
            .execute("UPDATE notes SET read = 1 WHERE id <= ?1", [last.row])?;
        Ok(())
    }

    /// The newest notes.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn latest_notes(&self, limit: usize) -> Sql<Vec<Note>> {
        notes(
            &self.conn,
            "notes n ORDER BY n.id DESC LIMIT ?1",
            [i64::try_from(limit).unwrap_or(i64::MAX)],
        )
    }

    /// # Errors
    /// The file could not be read.
    pub fn count_notes(&self) -> Sql<i64> {
        self.conn
            .query_row("SELECT count(*) FROM notes", [], |r| r.get(0))
    }

    /// Forgets the one fact or note whose id starts with `id`, with every note that holds what it said. What it said,
    /// or `Err` with why nothing was done.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn forget_one(&self, id: &str) -> Sql<Result<Forgotten, &'static str>> {
        let like = format!("{}%", id.replace(['%', '_'], ""));
        let found: Vec<(String, String, String, bool)> = self
            .conn
            .prepare(
                "SELECT uid, text, shown, 1 FROM facts WHERE uid LIKE ?1
                 UNION ALL SELECT uid, text, text, 0 FROM notes WHERE uid LIKE ?1 LIMIT 2",
            )?
            .query_map([like], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<Sql<_>>()?;
        let [(uid, text, shown, fact)] = &found[..] else {
            return Ok(Err(if found.is_empty() {
                "no memory has that id"
            } else {
                "more than one memory has an id starting like that: give more of it"
            }));
        };
        if *fact {
            self.forget(uid)?;
        }
        self.change(|conn| {
            conn.execute("DELETE FROM notes WHERE uid = ?1", [uid])?;
            scrub(conn, shown)
        })?;
        wipe_journal(&self.conn)?;
        Ok(Ok(Forgotten {
            id: uid.clone(),
            text: text.clone(),
            words: shown.clone(),
        }))
    }

    /// Notes that hold every one of these words go.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn forget_notes(&self, words: &str) -> Sql<usize> {
        let gone = self.change(|conn| scrub(conn, words))?;
        wipe_journal(&self.conn)?;
        Ok(gone)
    }
}

/// What was forgotten, for removing it elsewhere too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forgotten {
    pub id: String,
    pub text: String,
    pub words: String,
}
