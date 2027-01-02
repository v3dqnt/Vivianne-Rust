//! The calls for profiles and their projects (see `showcase`). Two need no sign-in: a person's page by handle, and
//! the search for people. Their answers carry handles, never sign-in ids.

use serde::Deserialize;
use serde_json::{Value, json};
use vivianne_projects::model::UserId;

use crate::api::{Request, Response, body, failure, refused};
use crate::backend::Backend;
use crate::showcase::{
    MOST_FOUND, MOST_PROJECTS, Project, Taken, like_pattern, plain_description, plain_handle,
    plain_project,
};

fn ok(body: Value) -> Response {
    Response { status: 200, body }
}

fn stored<T>(r: vivianne_projects::store::Stored<T>) -> Result<T, Response> {
    r.map_err(|e| refused(&e.into()))
}

/// A call that needs no sign-in, if this is one.
pub(crate) fn public<B: Backend>(
    db: &B,
    request: &Request<'_>,
    segments: &[&str],
    query: &str,
) -> Option<Response> {
    if request.method != "GET" {
        return None;
    }
    let answer = match segments {
        ["v1", "people"] => search(db, query),
        ["v1", "people", handle] => page(db, handle),
        _ => return None,
    };
    Some(answer.unwrap_or_else(|r| r))
}

fn search<B: Backend>(db: &B, query: &str) -> Result<Response, Response> {
    if query.trim().is_empty() || query.chars().count() > 60 {
        return Ok(ok(json!({ "people": [] })));
    }
    let found = stored(db.search_people(&like_pattern(query), MOST_FOUND))?;
    Ok(ok(json!({ "people": found })))
}

fn page<B: Backend>(db: &B, handle: &str) -> Result<Response, Response> {
    let Some(handle) = plain_handle(handle) else {
        return Err(failure(404, "no one has that address"));
    };
    let Some(user) = stored(db.user_by_handle(&handle))? else {
        return Err(failure(404, "no one has that address"));
    };
    let person = stored(db.person_of(&user))?.unwrap_or_default();
    let projects = stored(db.projects_of(&user, true))?;
    Ok(ok(json!({
        "handle": handle,
        "name": person.name,
        "bio": person.bio,
        "avatar": person.avatar,
        "banner": person.banner,
        "projects": projects.iter().map(visible).collect::<Vec<_>>(),
    })))
}

/// What a visitor sees of a project: not its switch.
fn visible(p: &Project) -> Value {
    json!({ "id": p.id, "name": p.name, "description": p.description, "language": p.language, "github": p.github })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetHandle {
    handle: String,
    #[serde(default)]
    hidden_from_search: Option<bool>,
}

#[derive(Deserialize)]
struct Sync {
    projects: Vec<Project>,
}

#[derive(Deserialize)]
struct Describe {
    description: String,
}

#[derive(Deserialize)]
struct Shown {
    shown: bool,
}

/// A signed-in call about the caller's own profile, if this is one.
pub(crate) fn route<B: Backend>(
    db: &B,
    user: &UserId,
    now: u64,
    segments: &[&str],
    request: &Request<'_>,
) -> Option<Result<Response, Response>> {
    Some(match (request.method, segments) {
        ("PUT", ["v1", "me", "handle"]) => set_handle(db, user, now, request),
        ("GET", ["v1", "me", "projects"]) => mine(db, user),
        ("PUT", ["v1", "me", "projects"]) => sync(db, user, now, request),
        ("PUT", ["v1", "me", "projects", id, "shown"]) => {
            let to: Shown = match body(request) {
                Ok(to) => to,
                Err(r) => return Some(Err(r)),
            };
            stored(db.set_shown(user, id, to.shown)).and_then(|found| found_or_404(found, db, user))
        }
        ("PUT", ["v1", "me", "projects", id, "description"]) => {
            let to: Describe = match body(request) {
                Ok(to) => to,
                Err(r) => return Some(Err(r)),
            };
            match plain_description(&to.description) {
                None => Err(failure(
                    400,
                    "a description is at most 300 characters of plain text",
                )),
                Some(text) => stored(db.describe(user, id, &text))
                    .and_then(|found| found_or_404(found, db, user)),
            }
        }
        ("DELETE", ["v1", "me", "projects", id]) => {
            stored(db.remove_project(user, id)).and_then(|found| found_or_404(found, db, user))
        }
        _ => return None,
    })
}

fn found_or_404<B: Backend>(found: bool, db: &B, user: &UserId) -> Result<Response, Response> {
    if found {
        mine(db, user)
    } else {
        Err(failure(404, "no such project"))
    }
}

fn mine<B: Backend>(db: &B, user: &UserId) -> Result<Response, Response> {
    let (handle, hidden) = stored(db.handle_of(user))?;
    let projects = stored(db.projects_of(user, false))?;
    Ok(ok(
        json!({ "handle": handle, "hiddenFromSearch": hidden, "projects": projects }),
    ))
}

fn set_handle<B: Backend>(
    db: &B,
    user: &UserId,
    now: u64,
    request: &Request<'_>,
) -> Result<Response, Response> {
    let to: SetHandle = body(request)?;
    let handle = plain_handle(&to.handle).ok_or_else(|| {
        failure(
            400,
            "a handle is 3 to 30 letters, digits or dashes, and not one of the site's own words",
        )
    })?;
    let hidden = match to.hidden_from_search {
        Some(h) => h,
        None => stored(db.handle_of(user))?.1,
    };
    match stored(db.set_handle(user, &handle, hidden, now))? {
        Taken::Yes => Err(failure(409, "someone already has that handle")),
        Taken::No => mine(db, user),
    }
}

fn sync<B: Backend>(
    db: &B,
    user: &UserId,
    now: u64,
    request: &Request<'_>,
) -> Result<Response, Response> {
    let sent: Sync = body(request)?;
    if sent.projects.len() > MOST_PROJECTS {
        return Err(failure(400, "too many projects in one sync"));
    }
    let plain: Option<Vec<Project>> = sent.projects.iter().map(plain_project).collect();
    let plain = plain.ok_or_else(|| {
        failure(
            400,
            "a project's id, name, description, language or link is not plain",
        )
    })?;
    let kept = stored(db.projects_of(user, false))?;
    let new = plain
        .iter()
        .filter(|p| !kept.iter().any(|k| k.id == p.id))
        .count();
    if kept.len() + new > MOST_PROJECTS {
        return Err(failure(400, "that is more projects than a profile keeps"));
    }
    stored(db.sync_projects(user, &plain, now))?;
    mine(db, user)
}
