//! The file one person's or one project's facts live in. `facts` is the truth; the word index follows it by triggers.
//! A fact whose `object` is set is also a link: from who it is about to who or what it names.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{Fact, Source};

/// The entity that is the person (or, in a project's store, the project).
pub(super) const ME: i64 = 1;

/// How long a write waits for another program's.
pub(super) const PATIENCE: std::time::Duration = std::time::Duration::from_secs(5);

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS entities (
    id INTEGER PRIMARY KEY, uid TEXT NOT NULL UNIQUE, kind TEXT NOT NULL, name TEXT NOT NULL, rev INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS names (
    norm TEXT NOT NULL, entity INTEGER NOT NULL, PRIMARY KEY (norm, entity)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS names_of ON names(entity);
CREATE TABLE IF NOT EXISTS aliases (uid TEXT PRIMARY KEY, entity INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS facts (
    id INTEGER PRIMARY KEY, uid TEXT NOT NULL UNIQUE, subject INTEGER NOT NULL, object INTEGER, slot TEXT, value TEXT NOT NULL, shown TEXT NOT NULL,
    text TEXT NOT NULL, source INTEGER NOT NULL, began INTEGER NOT NULL, ended INTEGER, learned INTEGER NOT NULL,
    replaced_by TEXT, private INTEGER NOT NULL, evidence TEXT, rev INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS facts_of ON facts(subject, slot, ended, value);
CREATE INDEX IF NOT EXISTS facts_by_value ON facts(slot, value) WHERE slot IS NOT NULL;
CREATE INDEX IF NOT EXISTS facts_to ON facts(object, slot, ended, subject) WHERE object IS NOT NULL;
CREATE INDEX IF NOT EXISTS facts_by_time ON facts(began);
CREATE VIRTUAL TABLE IF NOT EXISTS words USING fts5(
    text, content='facts', content_rowid='id', tokenize="porter unicode61 remove_diacritics 2 categories 'L* N* Co M*'"
);
CREATE TRIGGER IF NOT EXISTS facts_added AFTER INSERT ON facts BEGIN
    INSERT INTO words(rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER IF NOT EXISTS facts_gone AFTER DELETE ON facts BEGIN
    INSERT INTO words(words, rowid, text) VALUES ('delete', old.id, old.text);
END;
CREATE TRIGGER IF NOT EXISTS facts_said AFTER UPDATE OF text ON facts BEGIN
    INSERT INTO words(words, rowid, text) VALUES ('delete', old.id, old.text);
    INSERT INTO words(rowid, text) VALUES (new.id, new.text);
END;
CREATE TABLE IF NOT EXISTS gaps (
    id INTEGER PRIMARY KEY, uid TEXT NOT NULL UNIQUE, about TEXT NOT NULL UNIQUE, question TEXT NOT NULL,
    body TEXT NOT NULL, asked_for INTEGER NOT NULL, state TEXT NOT NULL, rev INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS gone (uid TEXT PRIMARY KEY, rev INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS deeds (id TEXT PRIMARY KEY, reply TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS clock (id INTEGER PRIMARY KEY CHECK (id = 1), rev INTEGER NOT NULL);
INSERT OR IGNORE INTO clock VALUES (1, 0);
INSERT OR IGNORE INTO entities VALUES (1, 'me', 'me', 'you', 0);
"#;

pub(super) type Sql<T> = rusqlite::Result<T>;

pub(super) fn open(path: &Path) -> Sql<Connection> {
    ready(Connection::open(path)?)
}

/// Makes an open database a memory.
pub(super) fn ready(conn: Connection) -> Sql<Connection> {
    conn.busy_timeout(PATIENCE)?;
    // `synchronous = FULL`: what was remembered is still there after a power cut.
    // `secure_delete`: what is forgotten is overwritten in the file, not only unlinked. The word index has its own
    // setting for the same thing.
    conn.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA secure_delete = ON;",
    )?;
    conn.execute_batch(SCHEMA)?;
    conn.execute_batch(super::notes::SCHEMA)?;
    conn.execute_batch(super::unsaid::SCHEMA)?;
    conn.execute(
        "INSERT INTO words(words, rank) VALUES ('secure-delete', 1)",
        [],
    )?;
    conn.set_prepared_statement_cache_capacity(64);
    Ok(conn)
}

/// The next revision: every change gets one, so a device can ask for what is new since the last it saw.
pub(super) fn tick(conn: &Connection) -> Sql<i64> {
    conn.prepare_cached("UPDATE clock SET rev = rev + 1 RETURNING rev")?
        .query_row([], |r| r.get(0))
}

pub(super) fn rev(conn: &Connection) -> Sql<i64> {
    conn.prepare_cached("SELECT rev FROM clock")?
        .query_row([], |r| r.get(0))
}

const COLUMNS: &str = "f.id, f.uid, f.subject, f.slot, f.value, f.text, f.source, f.began, f.ended, f.private, f.evidence, f.learned, f.shown, f.object";

fn fact(row: &Row<'_>) -> Sql<Fact> {
    Ok(Fact {
        row: row.get(0)?,
        id: row.get(1)?,
        subject: row.get(2)?,
        slot: row.get(3)?,
        value: row.get(4)?,
        text: row.get(5)?,
        source: Source::from_rank(row.get(6)?),
        began: row.get(7)?,
        ended: row.get(8)?,
        private: row.get(9)?,
        evidence: row.get(10)?,
        learned: row.get(11)?,
        shown: row.get(12)?,
        object: row.get(13)?,
    })
}

/// Facts `from ... WHERE ...` picks, as `f`.
pub(super) fn facts(
    conn: &Connection,
    tail: &str,
    values: impl rusqlite::Params,
) -> Sql<Vec<Fact>> {
    conn.prepare_cached(&format!("SELECT {COLUMNS} FROM {tail}"))?
        .query_map(values, fact)?
        .collect()
}

pub(super) fn by_id(conn: &Connection, uid: &str) -> Sql<Option<Fact>> {
    Ok(facts(conn, "facts f WHERE f.uid = ?1", [uid])?.pop())
}

pub(super) fn insert(conn: &Connection, fact: &Fact) -> Sql<()> {
    let rev = tick(conn)?;
    conn.prepare_cached(
        "INSERT INTO facts (uid, subject, slot, value, text, source, began, ended, learned, private, evidence, rev, shown, object)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
    )?
    .execute(params![
        fact.id,
        fact.subject,
        fact.slot,
        fact.value,
        fact.text,
        fact.source as i64,
        fact.began,
        fact.ended,
        fact.learned,
        fact.private,
        fact.evidence,
        rev,
        fact.shown,
        fact.object
    ])?;
    Ok(())
}

/// The fact stopped being true at `when`.
pub(super) fn close(conn: &Connection, uid: &str, when: i64, by: &str) -> Sql<()> {
    let rev = tick(conn)?;
    conn.prepare_cached(
        "UPDATE facts SET ended = ?2, replaced_by = ?3, rev = ?4 WHERE uid = ?1 AND ended IS NULL",
    )?
    .execute(params![uid, when, by, rev])?;
    // A question whether it is still right has nothing left to ask about.
    conn.prepare_cached(
        "DELETE FROM gaps WHERE state = 'open' AND about LIKE 'clash:' || ?1 || ':%'",
    )?
    .execute([uid])?;
    Ok(())
}

/// Empties the journal into the file and cuts it to nothing, so what was forgotten is not left there either. When
/// another connection is reading it is left for SQLite's own next checkpoint.
pub(super) fn wipe_journal(conn: &Connection) -> Sql<()> {
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
}

/// Removes a fact from the table and every index, leaves its id for other devices to remove too, and lets go of a
/// name that nothing is known about any more.
pub(super) fn forget(conn: &Connection, uid: &str) -> Sql<bool> {
    let Some(fact) = by_id(conn, uid)? else {
        return Ok(false);
    };
    super::unsaid::forgot(conn, &fact, &super::people::name(conn, fact.subject)?)?;
    conn.execute("DELETE FROM facts WHERE id = ?1", [fact.row])?;
    // A question about it goes too, and one that waits with the same words.
    conn.execute(
        "DELETE FROM gaps WHERE instr(body, ?1) > 0
         OR (length(?2) > 3 AND (instr(lower(body), lower(?2)) > 0 OR instr(lower(question), lower(?2)) > 0))",
        [uid, &fact.shown],
    )?;
    buried(conn, uid)?;
    for id in [Some(fact.subject), fact.object].into_iter().flatten() {
        let_go(conn, id)?;
    }
    if fact.subject != ME {
        super::gaps::reword(conn, &fact.shown)?;
    }
    Ok(true)
}

/// Drops someone or something no fact speaks of any more, at either end.
pub(super) fn let_go(conn: &Connection, id: i64) -> Sql<()> {
    let left: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM facts WHERE subject = ?1) OR EXISTS (SELECT 1 FROM facts WHERE object = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if id != ME && !left {
        drop_entity(conn, id)?;
    }
    Ok(())
}

fn buried(conn: &Connection, uid: &str) -> Sql<()> {
    let rev = tick(conn)?;
    conn.execute(
        "INSERT OR REPLACE INTO gone VALUES (?1, ?2)",
        params![uid, rev],
    )?;
    Ok(())
}

pub(super) fn drop_entity(conn: &Connection, id: i64) -> Sql<()> {
    let uid: Option<String> = conn
        .query_row("SELECT uid FROM entities WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    conn.execute("DELETE FROM names WHERE entity = ?1", [id])?;
    conn.execute("DELETE FROM aliases WHERE entity = ?1", [id])?;
    conn.execute("DELETE FROM entities WHERE id = ?1", [id])?;
    match uid {
        Some(uid) => {
            // What was waiting to be asked about them goes too: its words name them.
            conn.execute("DELETE FROM gaps WHERE instr(body, ?1) > 0", [&uid])?;
            buried(conn, &uid)
        }
        None => Ok(()),
    }
}
