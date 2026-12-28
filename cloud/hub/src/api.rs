//! The HTTP API without the sockets: a request in, a status and JSON out. Who is asking comes only from the token;
//! a `user` or `role` a body claims for the caller is not read. A project the caller may not see answers exactly
//! like one that does not exist.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use vivianne_projects::Filter;
use vivianne_projects::join::JoinError;
use vivianne_projects::membership::{RuleError, Status};
use vivianne_projects::model::{Project, ProjectId, UserId};
use vivianne_projects::review::PublishRequest;
use vivianne_projects::service::{Call, Error, NewProject, Projects};
use vivianne_projects::store::StoreError;
use vivianne_projects::wire::{
    self, Create, Decide, Directory, EditListing, Invite, Join, Listing, MineEntry, Offer,
    OwnRequest, Requested, SetLifecycle, SetProfile, SetRepository, SetRole, SetStatus,
    SetVisibility, Standing,
};

use crate::backend::Backend;
use crate::people::{Patch, Picture, plain_bio, plain_picture};
use crate::review_api;
use crate::sessions::{plain_name, random_hex, valid_user};

#[derive(Clone, Copy, Default)]
pub struct Request<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub query: &'a str,
    /// The token from the `Authorization` header. Never taken from the address.
    pub bearer: Option<&'a str>,
    pub idempotency_key: Option<&'a str>,
    pub body: &'a [u8],
}

impl std::fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Request")
            .field("body_bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, PartialEq)]
pub struct Response {
    pub status: u16,
    pub body: Value,
}

fn reply(status: u16, body: Value) -> Response {
    Response { status, body }
}

pub(crate) fn failure(status: u16, message: &str) -> Response {
    reply(status, json!({ "error": message }))
}

/// No operation makes more records with new ids than this.
const IDS_PER_CALL: usize = 1;
const NOT_FOUND: &str = "there is no such project";

pub(crate) fn refused(error: &Error) -> Response {
    let status = match error {
        Error::NotFound | Error::Join(JoinError::NotFound) => 404,
        Error::Rule(RuleError::Transition { .. } | RuleError::FinalOwner) => 409,
        Error::Denied(_)
        | Error::Rule(_)
        | Error::Join(JoinError::Blocked | JoinError::NotYours) => 403,
        Error::Invalid(_) | Error::Key | Error::Join(JoinError::Note) => 400,
        Error::Join(JoinError::Cooldown | JoinError::Queue) => 429,
        Error::Store(StoreError::Unavailable) => 503,
        Error::Join(_) | Error::Store(_) | Error::Lifecycle { .. } | Error::Newer => 409,
    };
    failure(status, &error.to_string())
}

fn answer<T>(result: Result<T, Error>, body: impl FnOnce(T) -> Value) -> Response {
    match result {
        Ok(value) => reply(200, body(value)),
        Err(error) => refused(&error),
    }
}

pub(crate) fn record(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// A query value as typed: `+` is a space and `%XX` a byte. Anything malformed stays as written.
fn decoded(value: &str) -> String {
    let mut out = Vec::with_capacity(value.len());
    let mut rest = value.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        rest = tail;
        match byte {
            b'+' => out.push(b' '),
            b'%' => match tail
                .get(..2)
                .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok())
            {
                Some(read) => {
                    out.push(read);
                    rest = &tail[2..];
                }
                None => out.push(b'%'),
            },
            other => out.push(other),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn body<T: DeserializeOwned>(request: &Request<'_>) -> Result<T, Response> {
    serde_json::from_slice(request.body)
        .map_err(|_| failure(400, "the request body is not what this call takes"))
}

fn parameter<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
}

/// Handles one request at time `now` (milliseconds since the Unix epoch).
#[must_use]
pub fn handle<B: Backend>(db: &B, now: u64, request: Request<'_>) -> Response {
    // Drawn before anything is done: without randomness there is no id that could not be guessed or collide.
    let drawn: Result<Vec<String>, StoreError> =
        (0..IDS_PER_CALL).map(|_| random_hex(16)).collect();
    let drawn = match drawn {
        Ok(drawn) => std::sync::Mutex::new(drawn),
        Err(error) => return refused(&error.into()),
    };
    let ids = move || {
        drawn
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop()
            .unwrap_or_default()
    };
    let projects = Projects {
        store: db,
        ids: &ids,
    };
    let segments: Vec<&str> = request.path.split('/').filter(|s| !s.is_empty()).collect();
    // The public directory is the one call that needs no sign-in.
    if request.method == "GET" && segments == ["v1", "directory"] {
        let filter = Filter::new(
            &decoded(parameter(request.query, "q").unwrap_or_default()),
            &decoded(parameter(request.query, "category").unwrap_or_default()),
        );
        let found = projects.directory(&filter, parameter(request.query, "after"), 50);
        return answer(found, |list| {
            record(&Directory {
                projects: list.iter().map(Listing::from).collect(),
            })
        });
    }
    let q = decoded(parameter(request.query, "q").unwrap_or_default());
    if let Some(answer) = crate::showcase_api::public(db, &request, &segments, &q) {
        return answer;
    }
    let user = match request.bearer.map(|token| db.user_of(token, now)) {
        Some(Ok(Some(user))) => user,
        Some(Err(error)) => return refused(&error.into()),
        None | Some(Ok(None)) => return failure(401, "sign in first"),
    };
    // Signing out ends the token that asks, and no other.
    if request.method == "POST" && segments == ["v1", "sign-out"] {
        return answer(
            db.revoke_token(request.bearer.unwrap_or_default())
                .map_err(Error::from),
            |()| json!({}),
        );
    }
    let correlation = match random_hex(8) {
        Ok(id) => id,
        Err(error) => return refused(&error.into()),
    };
    let call = Call {
        user,
        now,
        correlation,
    };
    match route(&projects, &call, &segments, &request) {
        Ok(response) | Err(response) => response,
    }
}

/// The known names of `users`, by id.
fn names<'a, B: Backend>(
    db: &B,
    users: impl Iterator<Item = &'a UserId>,
) -> Result<std::collections::BTreeMap<String, String>, Response> {
    let mut found = std::collections::BTreeMap::new();
    for user in users {
        if let Some(name) = db.name_of(user).map_err(|e| refused(&e.into()))? {
            found.insert(user.0.clone(), name);
        }
    }
    Ok(found)
}

/// The caller's own page.
fn me<B: Backend>(db: &B, user: &UserId) -> Result<Response, Response> {
    let person = db
        .person_of(user)
        .map_err(|e| refused(&e.into()))?
        .unwrap_or_default();
    Ok(reply(
        200,
        json!({ "user": user, "name": person.name, "bio": person.bio, "avatar": person.avatar, "banner": person.banner, "edited": person.edited }),
    ))
}

fn route<B: Backend>(
    projects: &Projects<'_, B>,
    call: &Call,
    segments: &[&str],
    request: &Request<'_>,
) -> Result<Response, Response> {
    let key = request.idempotency_key;
    if let Some(done) =
        crate::showcase_api::route(projects.store, &call.user, call.now, segments, request)
    {
        return done;
    }
    if let Some(done) =
        crate::friends_api::route(projects.store, &call.user, call.now, segments, request)
    {
        return done;
    }
    if let Some(done) =
        crate::threads_api::route(projects.store, &call.user, call.now, segments, request)
    {
        return done;
    }
    if let Some(done) =
        crate::jobs_api::route(projects.store, &call.user, call.now, segments, request)
    {
        return done;
    }
    if let Some(done) =
        crate::devices::route(projects.store, &call.user, call.now, segments, request)
    {
        return done;
    }
    if let Some(done) =
        crate::memory_api::route(projects.store, &call.user, call.now, segments, request)
    {
        return done;
    }
    if let Some(done) = crate::usage_api::route(projects.store, &call.user, segments, request) {
        return done;
    }
    Ok(match (request.method, segments) {
        ("GET", ["v1", "me"]) => me(projects.store, &call.user)?,
        ("PUT", ["v1", "me"]) => {
            let to: SetProfile = body(request)?;
            let name = match to.name.as_deref().map(plain_name) {
                None => None,
                Some(Some(name)) => Some(name.to_owned()),
                Some(None) => return Err(failure(400, "that is not a name")),
            };
            let bio = match to.bio.as_deref().map(plain_bio) {
                None => None,
                Some(Some(bio)) => Some(bio),
                Some(None) => return Err(failure(400, "that is not a bio")),
            };
            let picture = |which, path: Option<&String>| match path {
                None => Ok(None),
                Some(path) => plain_picture(&call.user, which, path)
                    .map(Some)
                    .ok_or_else(|| failure(400, "that is not a picture of yours")),
            };
            let avatar = picture(Picture::Avatar, to.avatar.as_ref())?;
            let banner = picture(Picture::Banner, to.banner.as_ref())?;
            projects
                .store
                .save_person(
                    &call.user,
                    &Patch {
                        name,
                        bio,
                        avatar,
                        banner,
                    },
                    call.now,
                )
                .map_err(|e| refused(&e.into()))?;
            me(projects.store, &call.user)?
        }
        ("GET", ["v1", "mine"]) => {
            let mine = projects.mine(call).map_err(|e| refused(&e))?;
            let requests = projects.my_requests(call).map_err(|e| refused(&e))?;
            let shown = wire::Mine {
                projects: mine
                    .iter()
                    .map(|m| MineEntry {
                        project: Listing::from(&m.project),
                        role: m.membership.role,
                        status: m.membership.status,
                    })
                    .collect(),
                requests: requests
                    .iter()
                    .map(|(r, p)| Requested {
                        request: OwnRequest::from(r),
                        project: p.as_ref().map(Listing::from),
                    })
                    .collect(),
            };
            reply(200, record(&shown))
        }
        ("POST", ["v1", "projects"]) => {
            let new: Create = body(request)?;
            let new = NewProject {
                slug: new.slug,
                name: new.name,
                summary: new.summary,
                visibility: new.visibility,
                join_policy: new.join_policy,
                about: new.about,
            };
            answer(projects.create(call, new, key), |p| record(&p))
        }
        ("POST", ["v1", "join-requests", id, "decide"]) => {
            let decide: Decide = body(request)?;
            let done = projects.decide_join(call, id, decide.revision, decide.approve_as);
            answer(done, |r| record(&r))
        }
        ("POST", ["v1", "join-requests", id, "withdraw"]) => {
            answer(projects.withdraw_join(call, id), |r| record(&r))
        }
        (_, ["v1", "reviews", rest @ ..]) => review_api::route(projects, call, rest, request)?,
        (_, ["v1", "projects", id, rest @ ..]) => {
            project_route(projects, call, &ProjectId((*id).to_owned()), rest, request)?
        }
        _ => failure(404, "there is no such call"),
    })
}

/// The project as stored, for the checks that look at it before a change; permission is the change's to decide.
fn current<B: Backend>(
    projects: &Projects<'_, B>,
    id: &ProjectId,
) -> Result<Option<Project>, Response> {
    projects.store.project(id).map_err(|e| refused(&e.into()))
}

/// A listed project's new words are checked as they are written.
fn edit_listing<B: Backend>(
    projects: &Projects<'_, B>,
    call: &Call,
    id: &ProjectId,
    to: EditListing,
) -> Result<Response, Response> {
    if let Some(before) = current(projects, id)? {
        let mut after = before.clone();
        after.name.clone_from(&to.name);
        after.summary.clone_from(&to.summary);
        after.about = to.about.clone();
        review_api::may_reword(&before, &after)?;
    }
    let done = projects.edit_listing(call, id, to.revision, to.name, &to.summary, to.about);
    if let Ok(project) = &done {
        review_api::reworded(projects.store, project)?;
    }
    Ok(answer(done, |p| record(&p)))
}

fn project_route<B: Backend>(
    projects: &Projects<'_, B>,
    call: &Call,
    id: &ProjectId,
    rest: &[&str],
    request: &Request<'_>,
) -> Result<Response, Response> {
    Ok(match (request.method, rest) {
        ("GET", []) => {
            // Members get the whole record; others only the listing.
            let member = projects
                .store
                .member(id, &call.user)
                .map_err(|e| refused(&e.into()))?;
            let inside = member.is_some_and(|m| m.status == Status::Active);
            answer(projects.view(call, id), |p| {
                if inside {
                    record(&p)
                } else {
                    record(&Listing::from(&p))
                }
            })
        }
        ("GET", ["me"]) => {
            let offered = projects.offered_to_me(call, id).map_err(|e| refused(&e))?;
            answer(projects.my_standing(call, id), |(membership, request)| {
                record(&Standing {
                    role: membership.as_ref().map(|m| m.role),
                    status: membership.as_ref().map(|m| m.status),
                    request: request.as_ref().map(OwnRequest::from),
                    offered_ownership: offered,
                })
            })
        }
        ("PUT", ["listing"]) => edit_listing(projects, call, id, body(request)?)?,
        ("PUT", ["visibility"]) => {
            let to: SetVisibility = body(request)?;
            if let Some(now) = current(projects, id)? {
                review_api::may_become(projects.store, &now, now.lifecycle, to.visibility)?;
            }
            answer(projects.set_visibility(call, id, to.visibility), |p| {
                record(&p)
            })
        }
        ("POST", ["publish"]) => {
            let asked: PublishRequest = body(request)?;
            review_api::publish(projects, call, id, asked, None)?
        }
        ("GET", ["review"]) => review_api::latest(projects, call, id)?,
        ("PUT", ["repository"]) => {
            let to: SetRepository = body(request)?;
            let done = projects.set_repository(call, id, to.revision, to.repository.as_deref());
            answer(done, |p| record(&p))
        }
        ("PUT", ["lifecycle"]) => {
            let to: SetLifecycle = body(request)?;
            if let Some(now) = current(projects, id)? {
                review_api::may_become(projects.store, &now, to.lifecycle, now.visibility)?;
            }
            answer(projects.set_lifecycle(call, id, to.lifecycle), |p| {
                record(&p)
            })
        }
        ("GET", ["members"]) => {
            let after = parameter(request.query, "after").map(UserId::from);
            let members = projects
                .members(call, id, after.as_ref())
                .map_err(|e| refused(&e))?;
            let names = names(projects.store, members.iter().map(|m| &m.user))?;
            reply(200, json!({ "members": members, "names": names }))
        }
        ("POST", ["invitations"]) => {
            let invite: Invite = body(request)?;
            if !valid_user(&invite.user) {
                return Err(failure(400, "that is not a user id"));
            }
            let made = projects.invite(call, id, &UserId(invite.user), invite.role);
            answer(made, |m| record(&m))
        }
        ("POST", ["invitations", "accept"]) => {
            answer(projects.accept_invite(call, id), |m| record(&m))
        }
        ("PUT", ["members", user, "role"]) => {
            let to: SetRole = body(request)?;
            let changed = projects.change_role(call, id, &UserId::from(*user), to.role);
            answer(changed, |m| record(&m))
        }
        ("PUT", ["members", user, "status"]) => {
            let to: SetStatus = body(request)?;
            let user = UserId::from(*user);
            let changed = projects.set_member_status(call, id, &user, to.status, to.block);
            answer(changed, |m| record(&m))
        }
        ("POST", ["join-requests"]) => {
            let join: Join = body(request)?;
            let made = projects.request_join(call, id, &join.note, request.idempotency_key);
            answer(made, |r| record(&r))
        }
        ("GET", ["join-requests"]) => {
            let waiting = projects
                .waiting_requests(call, id)
                .map_err(|e| refused(&e))?;
            let names = names(projects.store, waiting.iter().map(|r| &r.user))?;
            reply(200, json!({ "requests": waiting, "names": names }))
        }
        ("POST", ["owner", "offer"]) => {
            let offer: Offer = body(request)?;
            let user = UserId(offer.user);
            let done = projects.offer_ownership(call, id, &user, offer.confirmed);
            answer(done, |()| json!({}))
        }
        ("POST", ["owner", "accept"]) => {
            answer(projects.accept_ownership(call, id), |()| json!({}))
        }
        ("GET", ["audit"]) => answer(projects.audit_log(call, id), |e| json!({ "events": e })),
        (_, ["page", more @ ..]) => crate::page_api::route(projects, call, id, more, request)?,
        _ => failure(404, NOT_FOUND),
    })
}

#[cfg(test)]
#[path = "api_tests.rs"]
mod tests;
