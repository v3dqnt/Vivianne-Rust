//! The database's tables, and the steps that bring an older file up to them.

use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use vivianne_projects::about::searchable;
use vivianne_projects::model::Project;

pub(crate) const SCHEMA_VERSION: i64 = 4;

pub(crate) const SCHEMA: &str = "
CREATE TABLE projects (id TEXT PRIMARY KEY, slug TEXT NOT NULL UNIQUE, listed INTEGER NOT NULL,
    revision INTEGER NOT NULL, data TEXT NOT NULL);
CREATE TABLE members (project TEXT NOT NULL, user TEXT NOT NULL, removed INTEGER NOT NULL,
    revision INTEGER NOT NULL, data TEXT NOT NULL, PRIMARY KEY (project, user));
CREATE TABLE joins (id TEXT PRIMARY KEY, project TEXT NOT NULL, user TEXT NOT NULL, pending INTEGER NOT NULL,
    created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, revision INTEGER NOT NULL, data TEXT NOT NULL);
CREATE INDEX joins_of ON joins (project, user);
CREATE INDEX joins_pending ON joins (project, pending, created_at, id);
CREATE TABLE transfers (project TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE blocks (project TEXT NOT NULL, user TEXT NOT NULL, PRIMARY KEY (project, user));
CREATE TABLE keys (user TEXT NOT NULL, key TEXT NOT NULL, resource TEXT NOT NULL, PRIMARY KEY (user, key));
CREATE TABLE audit (seq INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT NOT NULL, data TEXT NOT NULL);
CREATE INDEX audit_of ON audit (project, seq);
CREATE TRIGGER audit_no_update BEFORE UPDATE ON audit BEGIN SELECT RAISE(ABORT, 'audit is append-only'); END;
CREATE TRIGGER audit_no_delete BEFORE DELETE ON audit BEGIN SELECT RAISE(ABORT, 'audit is append-only'); END;
CREATE TABLE sessions (hash BLOB PRIMARY KEY, user TEXT NOT NULL, expires_at INTEGER NOT NULL);
CREATE INDEX sessions_of ON sessions (user);
";

/// 1 to 2: what the directory is searched by, filled from the records already there.
fn to_two(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "ALTER TABLE projects ADD COLUMN category TEXT NOT NULL DEFAULT '';
         ALTER TABLE projects ADD COLUMN search TEXT NOT NULL DEFAULT '';
         CREATE INDEX members_by ON members (user, removed, project);
         CREATE INDEX joins_by ON joins (user, pending, created_at, id);",
    )?;
    let rows: Vec<(String, String)> = tx
        .prepare("SELECT id, data FROM projects")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, data) in rows {
        // A record this build cannot read stays unsearchable rather than stopping the service.
        if let Ok(project) = serde_json::from_str::<Project>(&data) {
            tx.execute(
                "UPDATE projects SET category = ?2, search = ?3 WHERE id = ?1",
                params![id, project.about.category, searchable(&project)],
            )?;
        }
    }
    Ok(())
}

/// 2 to 3: the names people signed in with.
fn to_three(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch("CREATE TABLE people (user TEXT PRIMARY KEY, name TEXT NOT NULL);")
}

/// 3 to 4: what a person says about themselves, beside the name.
fn to_four(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "ALTER TABLE people ADD COLUMN bio TEXT NOT NULL DEFAULT '';
         ALTER TABLE people ADD COLUMN avatar TEXT;
         ALTER TABLE people ADD COLUMN banner TEXT;
         ALTER TABLE people ADD COLUMN updated_at INTEGER NOT NULL DEFAULT 0;",
    )
}

/// Makes the tables of a new file (`version` 0), or brings an older one up, in one transaction.
pub(crate) fn upgrade(connection: &mut Connection, version: i64) -> rusqlite::Result<()> {
    if version >= SCHEMA_VERSION {
        return Ok(());
    }
    let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if version == 0 {
        tx.execute_batch(SCHEMA)?;
    }
    // Each step once: a file already at 2 has the search columns.
    if version < 2 {
        to_two(&tx)?;
    }
    if version < 3 {
        to_three(&tx)?;
    }
    to_four(&tx)?;
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    tx.commit()
}
