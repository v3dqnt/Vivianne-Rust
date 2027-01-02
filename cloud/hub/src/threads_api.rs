//! The calls for synced conversations (see `threads`). Every one needs a sign-in and reaches only the caller's own.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use vivianne_projects::model::UserId;

use crate::api::{Request, Response, body, failure, refused};
use crate::backend::Backend;
use crate::threads::{Kept, MOST_BYTES, MOST_THREADS, MOST_TOTAL, plain_id};

fn stored<T>(r: vivianne_projects::store::Stored<T>) -> Result<T, Response> {
    r.map_err(|e| refused(&e.into()))
}

#[derive(Deserialize)]
struct Putting {
    base_rev: u64,
    title: String,
    /// Base64 of the compressed conversation.
    body: String,
}

fn shown(t: &Kept) -> Value {
    json!({ "id": t.id, "rev": t.rev, "title": t.title, "updated_at": t.updated_at, "deleted": t.deleted })
}

fn ok(body: Value) -> Response {
    Response { status: 200, body }
}

/// The thread calls, if this is one.
pub(crate) fn route<B: Backend>(
    db: &B,
    user: &UserId,
    now: u64,
    segments: &[&str],
    request: &Request<'_>,
) -> Option<Result<Response, Response>> {
    Some(match (request.method, segments) {
        ("GET", ["v1", "threads"]) => stored(db.threads_of(user))
            .map(|all| ok(json!({ "threads": all.iter().map(shown).collect::<Vec<_>>() }))),
        ("GET", ["v1", "threads", id]) => get(db, user, id),
        ("PUT", ["v1", "threads", id]) => match body::<Putting>(request) {
            Ok(putting) => put(db, user, now, id, putting),
            Err(r) => Err(r),
        },
        ("DELETE", ["v1", "threads", id]) => match stored(db.delete_thread(user, id, now)) {
            Ok(true) => Ok(ok(json!({}))),
            Ok(false) => Err(missing()),
            Err(r) => Err(r),
        },
        _ => return None,
    })
}

fn missing() -> Response {
    failure(404, "no such conversation")
}

fn get<B: Backend>(db: &B, user: &UserId, id: &str) -> Result<Response, Response> {
    let kept = stored(db.thread_of(user, id))?.ok_or_else(missing)?;
    let mut reply = shown(&kept);
    reply["body"] = Value::String(STANDARD.encode(kept.body));
    Ok(ok(reply))
}

fn put<B: Backend>(
    db: &B,
    user: &UserId,
    now: u64,
    id: &str,
    new: Putting,
) -> Result<Response, Response> {
    if !plain_id(id) {
        return Err(failure(400, "that is not a conversation id"));
    }
    let packed = STANDARD
        .decode(&new.body)
        .map_err(|_| failure(400, "the request body is not what this call takes"))?;
    if packed.len() > MOST_BYTES || new.title.len() > 1000 {
        return Err(failure(413, "this conversation is too long to sync"));
    }
    let old = stored(db.thread_of(user, id))?;
    if let Some(old) = &old {
        if old.deleted {
            return Err(failure(410, "this conversation was deleted"));
        }
        // The reply to an earlier try was lost.
        if old.body == packed && old.title == new.title {
            return Ok(ok(shown(old)));
        }
    }
    let (count, bytes) = stored(db.thread_use(user))?;
    let replaced = old.as_ref().map_or(0, |o| o.body.len() as u64);
    if (old.is_none() && count >= MOST_THREADS)
        || bytes.saturating_sub(replaced) + packed.len() as u64 > MOST_TOTAL
    {
        return Err(failure(
            413,
            "your synced conversations are full; delete some",
        ));
    }
    let kept = Kept {
        id: id.to_owned(),
        rev: new.base_rev.saturating_add(1),
        title: new.title,
        updated_at: now,
        deleted: false,
        body: packed,
    };
    if !stored(db.put_thread(user, new.base_rev, &kept))? {
        return Err(failure(409, "it changed somewhere else since you read it"));
    }
    Ok(ok(shown(&kept)))
}
