//! The calls for friends (see `friends`). Every one needs a sign-in, and every answer names people by handle, never by
//! sign-in id: a person with no handle cannot be asked, and has to set one before asking.

use serde::Deserialize;
use serde_json::{Value, json};
use vivianne_projects::model::UserId;

use crate::api::{Request, Response, body, failure, refused};
use crate::backend::Backend;
use crate::friends::{Ask, Link, MOST_ASKED, MOST_FRIENDS, ask};
use crate::showcase::plain_handle;

fn stored<T>(r: vivianne_projects::store::Stored<T>) -> Result<T, Response> {
    r.map_err(|e| refused(&e.into()))
}

#[derive(Deserialize)]
struct Asking {
    handle: String,
}

/// The friends calls, if this is one.
pub(crate) fn route<B: Backend>(
    db: &B,
    user: &UserId,
    now: u64,
    segments: &[&str],
    request: &Request<'_>,
) -> Option<Result<Response, Response>> {
    Some(match (request.method, segments) {
        ("GET", ["v1", "friends"]) => list(db, user),
        ("POST", ["v1", "friends"]) => match body::<Asking>(request) {
            Ok(asking) => send(db, user, now, &asking.handle),
            Err(r) => Err(r),
        },
        ("POST", ["v1", "friends", handle, "accept"]) => accept(db, user, now, handle),
        ("DELETE", ["v1", "friends", handle]) => remove(db, user, handle),
        _ => return None,
    })
}

/// Who `handle` is, if anyone.
fn someone<B: Backend>(db: &B, handle: &str) -> Result<UserId, Response> {
    let missing = || failure(404, "no one has that handle");
    let handle = plain_handle(handle.trim().trim_start_matches('@')).ok_or_else(missing)?;
    stored(db.user_by_handle(&handle))?.ok_or_else(missing)
}

/// One person as a friends list shows them.
fn person<B: Backend>(db: &B, link: &Link) -> Result<Option<Value>, Response> {
    let (handle, _) = stored(db.handle_of(&link.other))?;
    // Someone who took their handle away cannot be named here; they come back when they set one.
    let Some(handle) = handle else {
        return Ok(None);
    };
    let page = stored(db.person_of(&link.other))?.unwrap_or_default();
    Ok(Some(
        json!({ "handle": handle, "name": page.name, "avatar": page.avatar, "since": link.at }),
    ))
}

fn list<B: Backend>(db: &B, user: &UserId) -> Result<Response, Response> {
    let links = stored(db.links_of(user))?;
    let (mut friends, mut asked_me, mut i_asked) = (Vec::new(), Vec::new(), Vec::new());
    for link in &links {
        let Some(shown) = person(db, link)? else {
            continue;
        };
        match (link.friends, link.asked) {
            (true, _) => friends.push(shown),
            (false, false) => asked_me.push(shown),
            (false, true) => i_asked.push(shown),
        }
    }
    let (handle, _) = stored(db.handle_of(user))?;
    Ok(Response {
        status: 200,
        body: json!({ "handle": handle, "friends": friends, "asked_me": asked_me, "i_asked": i_asked }),
    })
}

fn send<B: Backend>(db: &B, user: &UserId, now: u64, handle: &str) -> Result<Response, Response> {
    if stored(db.handle_of(user))?.0.is_none() {
        return Err(failure(
            409,
            "set a handle on your profile first, so they can see who asked",
        ));
    }
    let other = someone(db, handle)?;
    if other == *user {
        return Err(failure(400, "that is you"));
    }
    let existing = stored(db.link_between(user, &other))?;
    match ask(existing.as_ref()) {
        Ask::Already => {}
        Ask::Accept => stored(db.accept_friend(&other, user, now))?,
        Ask::Send => {
            let links = stored(db.links_of(user))?;
            if links.iter().filter(|l| !l.friends && l.asked).count() >= MOST_ASKED {
                return Err(failure(
                    429,
                    "too many requests are waiting; withdraw some first",
                ));
            }
            if links.iter().filter(|l| l.friends).count() >= MOST_FRIENDS {
                return Err(failure(
                    409,
                    "that is as many friends as one person can have",
                ));
            }
            stored(db.ask_friend(user, &other, now))?;
        }
    }
    list(db, user)
}

fn accept<B: Backend>(db: &B, user: &UserId, now: u64, handle: &str) -> Result<Response, Response> {
    let other = someone(db, handle)?;
    match stored(db.link_between(user, &other))? {
        Some(link) if !link.friends && !link.asked => stored(db.accept_friend(&other, user, now))?,
        Some(link) if link.friends => {}
        _ => return Err(failure(404, "they have not asked you")),
    }
    list(db, user)
}

fn remove<B: Backend>(db: &B, user: &UserId, handle: &str) -> Result<Response, Response> {
    let other = someone(db, handle)?;
    if stored(db.link_between(user, &other))?.is_none() {
        return Err(failure(404, "there is nothing between you"));
    }
    stored(db.drop_friend(user, &other))?;
    list(db, user)
}
