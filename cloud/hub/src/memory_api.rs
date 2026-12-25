//! The calls for a memory (see `memory`). Every one needs a sign-in and reaches only the caller's own. A device sends
//! what it wants done as a list; all of it is done as one change, and a list sent twice is done once.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use vivianne_facts::desk::{self, Heard};
use vivianne_facts::facts::{Memory, New, when};
use vivianne_projects::model::UserId;

use crate::api::{Request, Response, body, failure, refused};
use crate::backend::Backend;
use crate::memory::{MOST_BYTES, part};

/// Most things done in one call.
const MOST_DEEDS: usize = 200;
/// How often a change is tried again when another device's came first.
const TRIES: usize = 5;
/// The furthest a clock is from UTC, in minutes.
const DAY: i32 = 14 * 60;
/// Facts and notes a listing gives.
const LISTED: usize = 200;

#[derive(Deserialize)]
struct Doing {
    /// Made by the device, one for each list.
    id: String,
    deeds: Vec<Deed>,
    /// When it was said, in UTC milliseconds, for a list that waited for a connection. Now, when left out.
    said_at: Option<u64>,
    /// How many minutes the device's clock is ahead of UTC.
    #[serde(default)]
    offset: i32,
}

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
enum Deed {
    Remember {
        args: Value,
        #[serde(default)]
        heard: Heard,
    },
    Recall {
        args: Value,
    },
    Answer {
        args: Value,
        #[serde(default)]
        heard: Heard,
    },
    Forget {
        args: Value,
    },
    /// What goes beside a request.
    Beside {
        request: String,
        #[serde(default)]
        history: String,
        thread: Option<String>,
        #[serde(default)]
        begins: bool,
    },
    /// A finished turn.
    Note {
        thread: Option<String>,
        #[serde(default)]
        asked: String,
        #[serde(default)]
        result: String,
    },
    /// Facts a model drew from what the person said in `lines`.
    Learn {
        facts: Value,
        #[serde(default)]
        lines: Vec<String>,
    },
    /// A fact a device already decided on.
    Keep {
        new: Box<New>,
    },
    /// Forgets by the words of a fact, for one whose id differs between devices.
    Unsay {
        text: String,
    },
}

fn ok(body: Value) -> Response {
    Response { status: 200, body }
}

fn stored<T>(r: vivianne_projects::store::Stored<T>) -> Result<T, Response> {
    r.map_err(|e| refused(&e.into()))
}

/// Said without the reason: that could hold what the memory holds.
fn broken(_: impl std::fmt::Display) -> Response {
    eprintln!("viv-hub: a memory could not be worked on");
    failure(500, "your memory could not be read just now")
}

/// The memory calls, if this is one.
pub(crate) fn route<B: Backend>(
    db: &B,
    user: &UserId,
    now: u64,
    segments: &[&str],
    request: &Request<'_>,
) -> Option<Result<Response, Response>> {
    let ["v1", "memory", name, rest @ ..] = segments else {
        return None;
    };
    let part = part(name)?;
    Some(match (request.method, rest) {
        ("GET", []) => list(db, user, part),
        ("GET", ["rev"]) => stored(db.memory_rev(user, part)).map(|rev| ok(json!({ "rev": rev }))),
        ("GET", ["file"]) => file(db, user, part),
        ("POST", []) => match body::<Doing>(request) {
            Ok(doing) => work(db, user, part, now, &doing),
            Err(r) => Err(r),
        },
        ("DELETE", []) => erase(db, user, part, now),
        _ => return None,
    })
}

fn open<B: Backend>(db: &B, user: &UserId, part: &str) -> Result<(u64, Memory), Response> {
    Ok(match stored(db.memory_of(user, part))? {
        Some(held) => (held.rev, Memory::from_bytes(&held.body).map_err(broken)?),
        None => (0, Memory::fresh().map_err(broken)?),
    })
}

fn list<B: Backend>(db: &B, user: &UserId, part: &str) -> Result<Response, Response> {
    let (rev, m) = open(db, user, part)?;
    let facts: Vec<Value> = m
        .latest(LISTED)
        .map_err(broken)?
        .iter()
        .map(|hit| {
            json!({ "id": hit.id, "about": hit.about, "text": hit.text, "source": hit.source,
                "private": hit.private, "began": hit.began, "ended": hit.ended })
        })
        .collect();
    let notes: Vec<Value> = m
        .latest_notes(LISTED)
        .map_err(broken)?
        .iter()
        .map(|note| json!({ "id": note.id, "text": note.text, "at": note.at }))
        .collect();
    let counted = (m.count().map_err(broken)?, m.count_notes().map_err(broken)?);
    Ok(ok(
        json!({ "rev": rev, "facts": facts, "notes": notes, "fact_count": counted.0, "note_count": counted.1 }),
    ))
}

fn file<B: Backend>(db: &B, user: &UserId, part: &str) -> Result<Response, Response> {
    let held = stored(db.memory_of(user, part))?;
    let (rev, body) = held.map_or((0, String::new()), |h| (h.rev, STANDARD.encode(h.body)));
    Ok(ok(json!({ "rev": rev, "body": body })))
}

/// An empty memory in its place, so that a device with the old one sees that it changed.
fn erase<B: Backend>(db: &B, user: &UserId, part: &str, now: u64) -> Result<Response, Response> {
    for _ in 0..TRIES {
        let (rev, m) = open(db, user, part)?;
        let empty = when::during(at(now), 0, || m.emptied())
            .map_err(broken)?
            .to_bytes()
            .map_err(broken)?;
        if rev == 0 || stored(db.put_memory(user, part, rev, &empty, now))? {
            return Ok(ok(json!({})));
        }
    }
    Err(busy())
}

fn busy() -> Response {
    failure(409, "your memory is being changed from another device")
}

fn work<B: Backend>(
    db: &B,
    user: &UserId,
    part: &str,
    now: u64,
    doing: &Doing,
) -> Result<Response, Response> {
    if doing.deeds.len() > MOST_DEEDS || !(8..=64).contains(&doing.id.len()) {
        return Err(failure(400, "the request body is not what this call takes"));
    }
    for _ in 0..TRIES {
        let (rev, m) = open(db, user, part)?;
        if let Some(before) = m.done(&doing.id).map_err(broken)? {
            let replies: Value = serde_json::from_str(&before).unwrap_or(Value::Null);
            return Ok(ok(json!({ "rev": rev, "replies": replies })));
        }
        let start = m.changes();
        // A clock that runs ahead does not write into the future.
        let said = at(doing.said_at.unwrap_or(now).min(now));
        let replies = when::during(said, doing.offset.clamp(-DAY, DAY), || {
            doing
                .deeds
                .iter()
                .map(|deed| act(&m, deed))
                .collect::<rusqlite::Result<Vec<Value>>>()
        })
        .map_err(broken)?;
        if m.changes() == start {
            return Ok(ok(json!({ "rev": rev, "replies": replies })));
        }
        // What was forgotten is not kept in a reply either, this one's or an earlier one's.
        if doing
            .deeds
            .iter()
            .any(|deed| matches!(deed, Deed::Forget { .. } | Deed::Unsay { .. }))
        {
            m.hush().map_err(broken)?;
        }
        let again: Vec<Value> = doing
            .deeds
            .iter()
            .zip(&replies)
            .map(|(deed, reply)| match deed {
                Deed::Forget { .. } | Deed::Unsay { .. } => json!({ "text": "Forgotten." }),
                Deed::Recall { .. } | Deed::Beside { .. } => Value::Null,
                _ => reply.clone(),
            })
            .collect();
        m.did(&doing.id, &Value::Array(again).to_string(), at(now))
            .map_err(broken)?;
        let bytes = m.to_bytes().map_err(broken)?;
        if bytes.len() > MOST_BYTES {
            return Err(failure(413, "your memory is full; forget some of it"));
        }
        if stored(db.put_memory(user, part, rev, &bytes, now))? {
            return Ok(ok(json!({ "rev": rev + 1, "replies": replies })));
        }
    }
    Err(busy())
}

fn at(now: u64) -> i64 {
    i64::try_from(now).unwrap_or(i64::MAX)
}

fn act(m: &Memory, deed: &Deed) -> rusqlite::Result<Value> {
    let told = |reply: desk::Reply| json!(reply);
    Ok(match deed {
        Deed::Remember { args, heard } => told(desk::remember(m, args, heard)?),
        Deed::Recall { args } => told(desk::recall(m, args)?),
        Deed::Answer { args, heard } => told(desk::answer(m, args, heard)?),
        Deed::Forget { args } => told(desk::forget(m, args)?),
        Deed::Beside {
            request,
            history,
            thread,
            begins,
        } => json!(desk::beside(
            m,
            request,
            history,
            thread.as_deref(),
            *begins
        )?),
        Deed::Note {
            thread,
            asked,
            result,
        } => json!({ "kept": desk::note(m, thread.as_deref(), asked, result)? }),
        Deed::Learn { facts, lines } => json!({ "kept": desk::learn(m, facts, lines)? }),
        Deed::Keep { new } => {
            m.remember((**new).clone())?;
            json!({})
        }
        Deed::Unsay { text } => json!({ "forgotten": m.unsay(text)? }),
    })
}
