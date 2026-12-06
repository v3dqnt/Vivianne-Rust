//! Hivemind: while the app is idle, finished sessions are turned into clean training records kept on this machine. Off
//! unless the person turned it on, and it never sends anything.
//!
//! The order is fixed, and the model is a third party too: scrub the session, ask the model to reconstruct how the work
//! went, scrub what came back, look the whole record over once more, and drop it (never repair it) if anything
//! personal or secret is still in it.

pub mod record;
pub mod scrub;
pub mod store;

/// Prompt for the model that reconstructs how the work went.
pub use record::RECONSTRUCT_PROMPT;

use std::path::PathBuf;

use crate::store as threads;
use record::Record;

/// Seconds a session must have been quiet before it is read: 10 minutes.
pub const QUIET: u64 = 600;
/// Sessions older than this are not looked at: it is the latest work that is wanted.
pub const RECENT: u64 = 14 * 86_400;

/// The sessions to look at now: recently used, quiet for [`QUIET`], and not looked at in this state before.
///
/// # Errors
/// When the index cannot be opened.
pub fn due(at: u64) -> Result<Vec<(String, String)>, String> {
    let index = store::Index::open(&store::folder()?)?;
    let dir = threads::threads_dir()?;
    let mut found: Vec<(u64, String, String)> = threads::all_in(&dir)
        .into_iter()
        .filter(|t| {
            at.saturating_sub(t.updated_at) >= QUIET && at.saturating_sub(t.updated_at) <= RECENT
        })
        .map(|t| (t.updated_at, t.id.clone(), record::fingerprint(&t)))
        .filter(|(_, id, fingerprint)| !index.seen(id, fingerprint))
        .collect();
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    Ok(found
        .into_iter()
        .map(|(_, id, fingerprint)| (id, fingerprint))
        .collect())
}

/// What became of one session.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Kept,
    /// Not kept, and why.
    Left(String),
}

/// A session whose record is built and scrubbed, waiting for the model's reconstruction.
#[derive(Debug)]
pub struct Prepared {
    id: String,
    fingerprint: String,
    project: String,
    record: Record,
}

impl Prepared {
    /// The scrubbed session as the model that reconstructs the work is shown it.
    #[must_use]
    pub fn transcript(&self) -> String {
        record::transcript(&self.record, 24_000)
    }
}

/// Builds the record of one session. `Err(Outcome)` is a session that is not worth one, already noted as looked at.
///
/// # Errors
/// When the index cannot be opened or written.
pub fn prepare(id: &str, fingerprint: &str, at: u64) -> Result<Result<Prepared, Outcome>, String> {
    let index = store::Index::open(&store::folder()?)?;
    let thread = threads::load(id).ok_or_else(|| format!("there is no thread {id}"))?;
    match record::build(&thread) {
        Ok((record, _)) => Ok(Ok(Prepared {
            id: id.to_owned(),
            fingerprint: fingerprint.to_owned(),
            project: thread.workspace,
            record,
        })),
        Err(why) => {
            index.mark(id, fingerprint, &format!("left: {why}"), at)?;
            Ok(Err(Outcome::Left(why)))
        }
    }
}

/// Puts the model's reconstruction (if there was one) into the record, looks it over once more, and keeps it. A
/// reconstruction that is not as asked is dropped; the messages are still kept. A record with anything personal or
/// secret left in it is dropped whole, never repaired.
///
/// # Errors
/// When the index or a shard cannot be written.
pub fn finish(mut prepared: Prepared, reply: Option<&str>, at: u64) -> Result<Outcome, String> {
    let index = store::Index::open(&store::folder()?)?;
    if let Some(reply) = reply {
        let _ = record::attach(&mut prepared.record, reply, &prepared.project);
    }
    let (id, fingerprint) = (&prepared.id, &prepared.fingerprint);
    if record::leaks(&prepared.record, &prepared.project) {
        index.mark(
            id,
            fingerprint,
            "left: something personal was still in it",
            at,
        )?;
        return Ok(Outcome::Left(
            "something personal or secret was still in it".to_owned(),
        ));
    }
    let kept = index.keep(std::slice::from_ref::<Record>(&prepared.record), at)?;
    index.mark(
        id,
        fingerprint,
        if kept == 0 {
            "left: already kept"
        } else {
            "kept"
        },
        at,
    )?;
    Ok(if kept == 0 {
        Outcome::Left("the same work is already kept".to_owned())
    } else {
        Outcome::Kept
    })
}

/// The file an export is written to by default.
#[must_use]
pub fn export_path(at: u64) -> Option<PathBuf> {
    Some(
        store::folder()
            .ok()?
            .join("exports")
            .join(format!("hivemind-{at}.jsonl.zst")),
    )
}

/// Joins every kept record into one file and returns its path and how many records it holds.
///
/// # Errors
/// When there is nothing to export or the file cannot be written.
pub fn export(at: u64) -> Result<(PathBuf, usize), String> {
    let target = export_path(at).ok_or("no home folder")?;
    let index = store::Index::open(&store::folder()?)?;
    let count = index.export(&target)?;
    if count == 0 {
        let _ = std::fs::remove_file(&target);
        return Err("nothing has been kept yet".to_owned());
    }
    Ok((target, count))
}

/// How many records are kept, and how many bytes they take.
#[must_use]
pub fn totals() -> (u64, u64) {
    store::folder()
        .ok()
        .filter(|d| d.is_dir())
        .and_then(|d| store::Index::open(&d).ok())
        .map_or((0, 0), |i| i.totals())
}
