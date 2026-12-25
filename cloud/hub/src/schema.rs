//! The database's tables, and the steps that bring an older file up to them.

use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use vivianne_projects::about::searchable;
use vivianne_projects::model::Project;

pub(crate) const SCHEMA_VERSION: i64 = 13;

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

/// 4 to 5: a project page's pictures, videos, changelog and contributors.
fn to_five(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE page_media (project TEXT NOT NULL, id TEXT NOT NULL, kind TEXT NOT NULL,
             position INTEGER NOT NULL, file TEXT, url TEXT, caption TEXT NOT NULL, added_by TEXT NOT NULL,
             added_at INTEGER NOT NULL, PRIMARY KEY (project, id));
         CREATE TABLE page_changes (project TEXT NOT NULL, id TEXT NOT NULL, version TEXT NOT NULL,
             released_on TEXT NOT NULL, notes TEXT NOT NULL, written_by TEXT NOT NULL, written_at INTEGER NOT NULL,
             edited_at INTEGER NOT NULL, PRIMARY KEY (project, id));
         CREATE TABLE page_contributors (project TEXT NOT NULL, login TEXT NOT NULL, avatar TEXT,
             commits INTEGER NOT NULL, read_at INTEGER NOT NULL, PRIMARY KEY (project, login));
         CREATE TABLE page_contributor_reads (project TEXT PRIMARY KEY, read_at INTEGER NOT NULL);",
    )
}

/// 5 to 6: the check before a project is listed.
fn to_six(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE reviews (project TEXT PRIMARY KEY, state TEXT NOT NULL, checked_at INTEGER NOT NULL,
             data TEXT NOT NULL);
         CREATE INDEX reviews_by ON reviews (state, checked_at);",
    )
}

/// 6 to 7: a handle on each person's page, and the projects from their own computer.
fn to_seven(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "ALTER TABLE people ADD COLUMN handle TEXT;
         ALTER TABLE people ADD COLUMN hidden_from_search INTEGER NOT NULL DEFAULT 0;
         CREATE UNIQUE INDEX people_handle ON people (handle);
         CREATE TABLE profile_projects (user TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL,
             description TEXT NOT NULL, language TEXT, github TEXT, shown INTEGER NOT NULL DEFAULT 0,
             updated_at INTEGER NOT NULL, PRIMARY KEY (user, id));",
    )
}

/// 7 to 8: friends, one row per pair, whoever asked.
fn to_eight(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE friends (asker TEXT NOT NULL, answerer TEXT NOT NULL, friends INTEGER NOT NULL,
             at INTEGER NOT NULL, PRIMARY KEY (asker, answerer));
         CREATE INDEX friends_answerer ON friends (answerer);",
    )
}

/// 8 to 9: synced conversations.
fn to_nine(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE threads (member TEXT NOT NULL, id TEXT NOT NULL, rev INTEGER NOT NULL,
             title TEXT NOT NULL, updated_at INTEGER NOT NULL, deleted INTEGER NOT NULL, body BLOB NOT NULL,
             PRIMARY KEY (member, id));",
    )
}

/// 9 to 10: usage as devices report it.
fn to_ten(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE usage (member TEXT NOT NULL, device TEXT NOT NULL, day TEXT NOT NULL, model TEXT NOT NULL,
             requests INTEGER NOT NULL, input INTEGER NOT NULL, output INTEGER NOT NULL,
             cache_read INTEGER NOT NULL, cache_write INTEGER NOT NULL, cost_micros INTEGER NOT NULL,
             cost_partial INTEGER NOT NULL, PRIMARY KEY (member, device, day, model));",
    )
}

/// 10 to 11: jobs from the phone. The same names as on Postgres, since `jobs` writes its statements once.
fn to_eleven(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE hub_workers (member TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL,
             cloud INTEGER NOT NULL, seen_at INTEGER NOT NULL, seats TEXT NOT NULL, box_key TEXT NOT NULL,
             parcel BLOB NOT NULL, parcel_at INTEGER NOT NULL, PRIMARY KEY (member, id));
         CREATE TABLE hub_jobs (member TEXT NOT NULL, id TEXT NOT NULL, chat TEXT NOT NULL, seat TEXT NOT NULL,
             model TEXT NOT NULL, words TEXT NOT NULL, mac TEXT NOT NULL, parts INTEGER NOT NULL,
             status TEXT NOT NULL, worker TEXT NOT NULL, lease TEXT NOT NULL, lease_until INTEGER NOT NULL,
             cancel INTEGER NOT NULL, error TEXT NOT NULL, created_at INTEGER NOT NULL,
             updated_at INTEGER NOT NULL, PRIMARY KEY (member, id));
         CREATE TABLE hub_job_events (member TEXT NOT NULL, job TEXT NOT NULL, seq INTEGER NOT NULL,
             mark TEXT NOT NULL, kind TEXT NOT NULL, body TEXT NOT NULL, PRIMARY KEY (member, job, seq),
             UNIQUE (member, job, mark));
         CREATE TABLE hub_job_parts (member TEXT NOT NULL, job TEXT NOT NULL, dir TEXT NOT NULL,
             file INTEGER NOT NULL, part INTEGER NOT NULL, body BLOB NOT NULL,
             PRIMARY KEY (member, job, dir, file, part));",
    )
}

/// 11 to 12: a person's memory, by the same name as on Postgres.
fn to_twelve(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE hub_memories (member TEXT NOT NULL, part TEXT NOT NULL, rev INTEGER NOT NULL,
             updated_at INTEGER NOT NULL, body BLOB NOT NULL, PRIMARY KEY (member, part));",
    )
}

/// 12 to 13: devices, provider keys, daily use and cloud machines, by the same names as on Postgres.
fn to_thirteen(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE hub_devices (member TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL,
             sign_key TEXT NOT NULL, gone INTEGER NOT NULL, created_at INTEGER NOT NULL, PRIMARY KEY (member, id));
         CREATE TABLE hub_account_keys (member TEXT NOT NULL, name TEXT NOT NULL, rev INTEGER NOT NULL,
             updated_at INTEGER NOT NULL, deleted INTEGER NOT NULL, body BLOB NOT NULL, PRIMARY KEY (member, name));
         CREATE TABLE hub_use (member TEXT NOT NULL, what TEXT NOT NULL, day INTEGER NOT NULL,
             used INTEGER NOT NULL, PRIMARY KEY (member, what, day));
         CREATE TABLE hub_machines (member TEXT PRIMARY KEY, id TEXT NOT NULL, box TEXT NOT NULL,
             token BLOB NOT NULL, state TEXT NOT NULL, why TEXT NOT NULL, started_at INTEGER NOT NULL,
             awake_until INTEGER NOT NULL, lock_until INTEGER NOT NULL);
         CREATE INDEX hub_machines_token ON hub_machines (token);",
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
    if version < 4 {
        to_four(&tx)?;
    }
    if version < 5 {
        to_five(&tx)?;
    }
    if version < 6 {
        to_six(&tx)?;
    }
    if version < 7 {
        to_seven(&tx)?;
    }
    if version < 8 {
        to_eight(&tx)?;
    }
    if version < 9 {
        to_nine(&tx)?;
    }
    if version < 10 {
        to_ten(&tx)?;
    }
    if version < 11 {
        to_eleven(&tx)?;
    }
    if version < 12 {
        to_twelve(&tx)?;
    }
    if version < 13 {
        to_thirteen(&tx)?;
    }
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    tx.commit()
}
