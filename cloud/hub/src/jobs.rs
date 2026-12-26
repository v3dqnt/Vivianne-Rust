//! Jobs from a person's phone to their own worker (`docs/plans/phone-jobs.md`): who is here, what waits, what came of
//! it, and the files. Every statement names the member, so one account never reaches another's.
//!
//! The statements are written once, for SQLite (schema 11) and Postgres
//! (`cloud/supabase/migrations/0015_jobs.sql`) alike: numbered values first appear in order (SQLite numbers them by
//! appearance), and every column is text, a whole number or bytes.

use serde::{Deserialize, Serialize};
use vivianne_projects::jobs::{AWAY_AFTER_MS, Event, Folder, LEASE_MS, Seat, Status};
use vivianne_projects::model::UserId;
use vivianne_projects::store::{StoreError, Stored};

/// The most jobs kept for one person, and the most bytes of files.
pub const MOST_JOBS: u64 = 200;
pub const MOST_KEPT_BYTES: u64 = 60 * 1024 * 1024;
/// The most events in one job, and the most bytes in them.
pub const MOST_EVENTS: u64 = 2000;
pub const MOST_EVENT_BYTES: u64 = 1024 * 1024;
pub const MOST_WORKERS: usize = 10;
const DAY: u64 = 24 * 60 * 60 * 1000;
const KEPT_FOR: u64 = 7 * DAY;

/// One value in a statement or a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Int(i64),
    Bytes(Vec<u8>),
}

impl From<&str> for Cell {
    fn from(v: &str) -> Self {
        Self::Text(v.to_owned())
    }
}
impl From<u64> for Cell {
    fn from(v: u64) -> Self {
        Self::Int(i64::try_from(v).unwrap_or(i64::MAX))
    }
}
impl From<&[u8]> for Cell {
    fn from(v: &[u8]) -> Self {
        Self::Bytes(v.to_vec())
    }
}

/// What a database does for the statements here.
pub trait Cells {
    /// How many rows it changed.
    fn change(&self, sql: &str, values: &[Cell]) -> Stored<u64>;
    fn read(&self, sql: &str, values: &[Cell]) -> Stored<Vec<Vec<Cell>>>;
}

/// The columns of one row, taken in order.
pub(crate) struct Row(std::vec::IntoIter<Cell>);

impl Row {
    pub(crate) fn text(&mut self) -> Stored<String> {
        match self.0.next() {
            Some(Cell::Text(v)) => Ok(v),
            _ => Err(StoreError::Unavailable),
        }
    }
    pub(crate) fn int(&mut self) -> Stored<u64> {
        match self.0.next() {
            Some(Cell::Int(v)) => Ok(u64::try_from(v).unwrap_or(0)),
            _ => Err(StoreError::Unavailable),
        }
    }
    pub(crate) fn bytes(&mut self) -> Stored<Vec<u8>> {
        match self.0.next() {
            Some(Cell::Bytes(v)) => Ok(v),
            _ => Err(StoreError::Unavailable),
        }
    }
}

pub(crate) fn rows<T>(
    db: &impl Cells,
    sql: &str,
    values: &[Cell],
    read: impl Fn(&mut Row) -> Stored<T>,
) -> Stored<Vec<T>> {
    db.read(sql, values)?
        .into_iter()
        .map(|r| read(&mut Row(r.into_iter())))
        .collect()
}

pub(crate) fn one<T>(
    db: &impl Cells,
    sql: &str,
    values: &[Cell],
    read: impl Fn(&mut Row) -> Stored<T>,
) -> Stored<Option<T>> {
    Ok(rows(db, sql, values, read)?.into_iter().next())
}

macro_rules! cells {
    ($($v:expr),* $(,)?) => { &[$(Cell::from($v)),*] };
}
pub(crate) use cells;

#[derive(Debug, Clone)]
pub struct Worker {
    pub id: String,
    pub name: String,
    pub cloud: bool,
    pub seen_at: u64,
    pub offer: Offer,
    pub key: String,
    pub parcel_at: u64,
}

impl Worker {
    #[must_use]
    pub fn live(&self, now: u64) -> bool {
        self.seen_at.saturating_add(AWAY_AFTER_MS) >= now
    }
}

/// What a worker can do, as the `seats` column keeps it: only its seats, as rows from before this are, or all three.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub seats: Vec<Seat>,
    /// `vivianne_projects::jobs::WORKER_TAKES`, as its last call said. Empty: an older one.
    pub supports: Vec<String>,
    /// `None`: it has not sent them.
    pub projects: Option<Vec<Folder>>,
}

impl Offer {
    fn read(text: &str) -> Self {
        serde_json::from_str::<Self>(text).unwrap_or_else(|_| Self {
            seats: serde_json::from_str(text).unwrap_or_default(),
            ..Self::default()
        })
    }
}

#[derive(Debug, Clone)]
pub struct Job {
    pub id: String,
    pub chat: String,
    pub seat: String,
    pub model: String,
    pub order: String,
    pub mac: String,
    /// How many parts of files the order says there are.
    pub parts: u64,
    pub status: Status,
    pub worker: String,
    pub lease: String,
    pub cancel: bool,
    pub error: String,
    pub created_at: u64,
    pub updated_at: u64,
}

const JOB: &str = "id, chat, seat, model, words, mac, parts, status, worker, lease, cancel, error, created_at, \
                   updated_at";

fn job(r: &mut Row) -> Stored<Job> {
    Ok(Job {
        id: r.text()?,
        chat: r.text()?,
        seat: r.text()?,
        model: r.text()?,
        order: r.text()?,
        mac: r.text()?,
        parts: r.int()?,
        status: Status::parse(&r.text()?).ok_or(StoreError::Unavailable)?,
        worker: r.text()?,
        lease: r.text()?,
        cancel: r.int()? != 0,
        error: r.text()?,
        created_at: r.int()?,
        updated_at: r.int()?,
    })
}

/// One person's jobs and workers.
#[derive(Debug)]
pub struct Jobs<'a, D> {
    pub db: &'a D,
    pub member: &'a UserId,
    pub now: u64,
}

impl<D: Cells> Jobs<'_, D> {
    fn me(&self) -> &str {
        &self.member.0
    }

    /// Nothing runs in the background, so whoever calls next ends the jobs whose worker went away.
    pub fn end_lost(&self) -> Stored<()> {
        self.db.change(
            "UPDATE hub_jobs SET status = 'failed', error = $1, updated_at = $2 \
             WHERE member = $3 AND status = 'running' AND lease_until < $4",
            cells![
                "The computer doing this went away before it finished.",
                self.now,
                self.me(),
                self.now
            ],
        )?;
        Ok(())
    }

    /// Deletes what was sent for jobs that are over, and everything a week old.
    pub fn tidy(&self) -> Stored<()> {
        self.db.change(
            "DELETE FROM hub_job_parts WHERE member = $1 AND dir = 'in' AND job IN \
             (SELECT id FROM hub_jobs WHERE member = $1 AND status IN ('done', 'failed', 'cancelled'))",
            cells![self.me()],
        )?;
        let old = "(SELECT id FROM hub_jobs WHERE member = $1 AND status <> 'running' AND (updated_at < $2 \
                   OR (status = 'uploading' AND updated_at < $3)))";
        let values = cells![
            self.me(),
            self.now.saturating_sub(KEPT_FOR),
            self.now.saturating_sub(DAY)
        ];
        for table in ["hub_job_parts", "hub_job_events"] {
            let sql = format!("DELETE FROM {table} WHERE member = $1 AND job IN {old}");
            self.db.change(&sql, values)?;
        }
        let sql = format!("DELETE FROM hub_jobs WHERE member = $1 AND id IN {old}");
        self.db.change(&sql, values)?;
        Ok(())
    }

    pub fn workers(&self) -> Stored<Vec<Worker>> {
        rows(
            self.db,
            "SELECT id, name, cloud, seen_at, seats, box_key, parcel_at FROM hub_workers WHERE member = $1 \
             ORDER BY seen_at DESC, id",
            cells![self.me()],
            |r| {
                Ok(Worker {
                    id: r.text()?,
                    name: r.text()?,
                    cloud: r.int()? != 0,
                    seen_at: r.int()?,
                    offer: Offer::read(&r.text()?),
                    key: r.text()?,
                    parcel_at: r.int()?,
                })
            },
        )
    }

    pub fn see(&self, id: &str, name: &str, cloud: bool) -> Stored<()> {
        self.db.change(
            "INSERT INTO hub_workers (member, id, name, cloud, seen_at, seats, box_key, parcel, parcel_at) \
             VALUES ($1, $2, $3, $4, $5, '', '', $6, 0) ON CONFLICT (member, id) DO UPDATE SET \
             name = excluded.name, cloud = excluded.cloud, seen_at = excluded.seen_at",
            cells![self.me(), id, name, u64::from(cloud), self.now, &[][..]],
        )?;
        Ok(())
    }

    pub fn set_offer(&self, id: &str, offer: &Offer) -> Stored<()> {
        let seats = serde_json::to_string(offer).unwrap_or_default();
        self.db.change(
            "UPDATE hub_workers SET seats = $1 WHERE member = $2 AND id = $3",
            cells![seats.as_str(), self.me(), id],
        )?;
        Ok(())
    }

    /// A new key makes what was sealed to the old one useless.
    pub fn set_key(&self, id: &str, key: &str) -> Stored<()> {
        self.db.change(
            "UPDATE hub_workers SET box_key = $1, parcel = $2, parcel_at = 0 \
             WHERE member = $3 AND id = $4 AND box_key <> $1",
            cells![key, &[][..], self.me(), id],
        )?;
        Ok(())
    }

    /// `false` when the worker is gone or has another key by now.
    pub fn put_parcel(&self, id: &str, key: &str, sealed: &[u8]) -> Stored<bool> {
        Ok(self.db.change(
            "UPDATE hub_workers SET parcel = $1, parcel_at = $2 WHERE member = $3 AND id = $4 AND box_key = $5",
            cells![sealed, self.now, self.me(), id, key],
        )? == 1)
    }

    pub fn parcel(&self, id: &str) -> Stored<Option<Vec<u8>>> {
        one(
            self.db,
            "SELECT parcel FROM hub_workers WHERE member = $1 AND id = $2 AND parcel_at > 0",
            cells![self.me(), id],
            Row::bytes,
        )
    }

    pub fn forget(&self, id: &str) -> Stored<bool> {
        let sql = "DELETE FROM hub_workers WHERE member = $1 AND id = $2";
        Ok(self.db.change(sql, cells![self.me(), id])? == 1)
    }

    /// `false` if there is one with that id.
    pub fn add(&self, new: &Job) -> Stored<bool> {
        Ok(self.db.change(
            "INSERT INTO hub_jobs (member, id, chat, seat, model, words, mac, parts, status, worker, lease, \
             lease_until, cancel, error, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'uploading', '', '', 0, 0, '', $9, $10) ON CONFLICT DO NOTHING",
            cells![
                self.me(),
                new.id.as_str(),
                new.chat.as_str(),
                new.seat.as_str(),
                new.model.as_str(),
                new.order.as_str(),
                new.mac.as_str(),
                new.parts,
                self.now,
                self.now
            ],
        )? == 1)
    }

    pub fn job(&self, id: &str) -> Stored<Option<Job>> {
        let sql = format!("SELECT {JOB} FROM hub_jobs WHERE member = $1 AND id = $2");
        one(self.db, &sql, cells![self.me(), id], job)
    }

    /// Oldest first.
    pub fn all(&self) -> Stored<Vec<Job>> {
        let sql = format!("SELECT {JOB} FROM hub_jobs WHERE member = $1 ORDER BY created_at, id");
        rows(self.db, &sql, cells![self.me()], job)
    }

    pub fn waiting(&self) -> Stored<Vec<Job>> {
        let sql = format!(
            "SELECT {JOB} FROM hub_jobs WHERE member = $1 AND status = 'queued' ORDER BY created_at, id"
        );
        rows(self.db, &sql, cells![self.me()], job)
    }

    /// `false` when it is no longer `from`.
    pub fn turn(&self, id: &str, from: Status, to: Status) -> Stored<bool> {
        Ok(self.db.change(
            "UPDATE hub_jobs SET status = $1, updated_at = $2 WHERE member = $3 AND id = $4 AND status = $5",
            cells![to.as_str(), self.now, self.me(), id, from.as_str()],
        )? == 1)
    }

    /// Of any number asking for a waiting job, one gets it.
    pub fn claim(&self, id: &str, worker: &str, lease: &str) -> Stored<bool> {
        Ok(self.db.change(
            "UPDATE hub_jobs SET status = 'running', worker = $1, lease = $2, lease_until = $3, updated_at = $4 \
             WHERE member = $5 AND id = $6 AND status = 'queued'",
            cells![
                worker,
                lease,
                self.now + LEASE_MS,
                self.now,
                self.me(),
                id
            ],
        )? == 1)
    }

    /// Keeps a job for the worker that has it. `false`: it is not that worker's any more.
    pub fn hold(&self, id: &str, lease: &str) -> Stored<bool> {
        Ok(self.db.change(
            "UPDATE hub_jobs SET lease_until = $1 WHERE member = $2 AND id = $3 AND status = 'running' \
             AND lease = $4 AND lease_until >= $5",
            cells![self.now + LEASE_MS, self.me(), id, lease, self.now],
        )? == 1)
    }

    pub fn finish(&self, id: &str, lease: &str, to: Status, error: &str) -> Stored<bool> {
        Ok(self.db.change(
            "UPDATE hub_jobs SET status = $1, error = $2, updated_at = $3 WHERE member = $4 AND id = $5 \
             AND status = 'running' AND lease = $6 AND lease_until >= $7",
            cells![to.as_str(), error, self.now, self.me(), id, lease, self.now],
        )? == 1)
    }

    pub fn ask_to_stop(&self, id: &str) -> Stored<()> {
        self.db.change(
            "UPDATE hub_jobs SET cancel = 1 WHERE member = $1 AND id = $2 AND status = 'running'",
            cells![self.me(), id],
        )?;
        Ok(())
    }

    /// Adds an event under the next number. The same `mark` again changes nothing.
    pub fn say(&self, id: &str, mark: &str, kind: &str, body: &str) -> Stored<bool> {
        for _ in 0..5 {
            let added = self.db.change(
                "INSERT INTO hub_job_events (member, job, seq, mark, kind, body) \
                 SELECT $1, $2, COALESCE(MAX(seq), 0) + 1, $3, $4, $5 FROM hub_job_events \
                 WHERE member = $1 AND job = $2 ON CONFLICT DO NOTHING",
                cells![self.me(), id, mark, kind, body],
            )?;
            if added == 1 {
                return Ok(true);
            }
            if self.said(id, mark)? {
                return Ok(false);
            }
            // Another event took the number between reading and writing it.
        }
        Err(StoreError::Conflict)
    }

    pub fn said(&self, id: &str, mark: &str) -> Stored<bool> {
        let sql = "SELECT seq FROM hub_job_events WHERE member = $1 AND job = $2 AND mark = $3";
        Ok(one(self.db, sql, cells![self.me(), id, mark], Row::int)?.is_some())
    }

    /// How many events a job has, and their bytes.
    pub fn talk(&self, id: &str) -> Stored<(u64, u64)> {
        let sql = "SELECT COUNT(*), CAST(COALESCE(SUM(octet_length(body)), 0) AS BIGINT) FROM hub_job_events \
                   WHERE member = $1 AND job = $2";
        let found = one(self.db, sql, cells![self.me(), id], |r| {
            Ok((r.int()?, r.int()?))
        })?;
        Ok(found.unwrap_or_default())
    }

    pub fn events(&self, id: &str, after: u64) -> Stored<Vec<Event>> {
        rows(
            self.db,
            "SELECT seq, kind, body FROM hub_job_events WHERE member = $1 AND job = $2 AND seq > $3 ORDER BY seq",
            cells![self.me(), id, after],
            |r| {
                Ok(Event {
                    seq: r.int()?,
                    kind: r.text()?,
                    body: serde_json::from_str(&r.text()?).unwrap_or_default(),
                })
            },
        )
    }

    pub fn put_part(&self, id: &str, dir: &str, file: u64, part: u64, body: &[u8]) -> Stored<()> {
        self.db.change(
            "INSERT INTO hub_job_parts (member, job, dir, file, part, body) VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (member, job, dir, file, part) DO UPDATE SET body = excluded.body",
            cells![self.me(), id, dir, file, part, body],
        )?;
        Ok(())
    }

    pub fn part(&self, id: &str, dir: &str, file: u64, part: u64) -> Stored<Option<Vec<u8>>> {
        one(
            self.db,
            "SELECT body FROM hub_job_parts WHERE member = $1 AND job = $2 AND dir = $3 AND file = $4 AND part = $5",
            cells![self.me(), id, dir, file, part],
            Row::bytes,
        )
    }

    /// How many parts are there one way, and their bytes.
    pub fn parts(&self, id: &str, dir: &str) -> Stored<(u64, u64)> {
        let sql = "SELECT COUNT(*), CAST(COALESCE(SUM(octet_length(body)), 0) AS BIGINT) FROM hub_job_parts \
                   WHERE member = $1 AND job = $2 AND dir = $3";
        let found = one(self.db, sql, cells![self.me(), id, dir], |r| {
            Ok((r.int()?, r.int()?))
        })?;
        Ok(found.unwrap_or_default())
    }

    /// The bytes of files kept for this person, all jobs together.
    pub fn kept(&self) -> Stored<u64> {
        let sql = "SELECT CAST(COALESCE(SUM(octet_length(body)), 0) AS BIGINT) FROM hub_job_parts WHERE member = $1";
        Ok(one(self.db, sql, cells![self.me()], Row::int)?.unwrap_or(0))
    }
}

#[cfg(feature = "sqlite")]
mod on_sqlite {
    use rusqlite::params_from_iter;
    use rusqlite::types::{ToSqlOutput, Value, ValueRef};
    use vivianne_projects::store::Stored;

    use super::{Cell, Cells};
    use crate::backend::unavailable;
    use crate::sqlite::Database;

    impl rusqlite::ToSql for Cell {
        fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
            Ok(match self {
                Self::Text(v) => ToSqlOutput::Borrowed(ValueRef::Text(v.as_bytes())),
                Self::Int(v) => ToSqlOutput::Owned(Value::Integer(*v)),
                Self::Bytes(v) => ToSqlOutput::Borrowed(ValueRef::Blob(v)),
            })
        }
    }

    impl Cells for Database {
        fn change(&self, sql: &str, values: &[Cell]) -> Stored<u64> {
            self.connection()
                .execute(sql, params_from_iter(values))
                .map(|n| n as u64)
                .map_err(unavailable)
        }

        fn read(&self, sql: &str, values: &[Cell]) -> Stored<Vec<Vec<Cell>>> {
            let c = self.connection();
            let mut statement = c.prepare(sql).map_err(unavailable)?;
            let width = statement.column_count();
            let mut found = statement
                .query(params_from_iter(values))
                .map_err(unavailable)?;
            let mut out = Vec::new();
            while let Some(row) = found.next().map_err(unavailable)? {
                let mut cells = Vec::with_capacity(width);
                for at in 0..width {
                    cells.push(match row.get::<_, Value>(at).map_err(unavailable)? {
                        Value::Text(v) => Cell::Text(v),
                        Value::Integer(v) => Cell::Int(v),
                        Value::Blob(v) => Cell::Bytes(v),
                        other => return Err(unavailable(format_args!("a {other:?} cell"))),
                    });
                }
                out.push(cells);
            }
            Ok(out)
        }
    }
}
