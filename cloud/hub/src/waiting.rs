//! Long polling for jobs. A call with `?wait=<seconds>` that has nothing to say is held until something changes, so a
//! computer picks work up and a phone hears of it at once instead of at its next look. A reply that was held says
//! `"waited": true`: a caller that does not see it keeps its own pace, as it must with a service that knows none of
//! this. A change made through this process wakes at once; one made through another is found by looking again.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio::time::Instant;
use vivianne_projects::jobs::{Next, Status};
use vivianne_projects::model::UserId;

use crate::answer::Incoming;
use crate::api::{self, Response};
use crate::backend::Backend;
use crate::jobs::Jobs;

/// The longest a call is held, unless `HUB_WAIT_SECONDS` says another; 0 holds none. Callers give up after 15.
const MOST_SECONDS: u64 = 10;
/// How soon a change made through another process is found.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

static CHANGED: Notify = Notify::const_new();

/// Called after every request: one that may have changed a job wakes whoever is held.
pub(crate) fn wrote(method: &str, path: &str, status: u16) {
    // A computer saying it is still there changes nothing anyone waits for.
    if method != "GET"
        && status < 300
        && (path.starts_with("/v1/jobs") || path.starts_with("/v1/workers"))
        && !path.ends_with("/next")
    {
        CHANGED.notify_waiters();
    }
}

fn most() -> u64 {
    std::env::var("HUB_WAIT_SECONDS")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(MOST_SECONDS)
        .min(MOST_SECONDS * 2)
}

fn asked<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query
        .split('&')
        .find_map(|p| p.strip_prefix(name)?.strip_prefix('='))
}

/// What the call is about. `None`: it is not one that can be held.
enum About {
    Computer {
        id: String,
        working: Option<String>,
        read: u64,
    },
    Job {
        id: String,
        after: u64,
        was: String,
    },
}

fn about(request: &Incoming) -> Option<About> {
    let segments: Vec<&str> = request.path.trim_start_matches('/').split('/').collect();
    match (request.method.as_str(), segments.as_slice()) {
        ("POST", ["v1", "workers", id, "next"]) => {
            let next: Next = serde_json::from_slice(&request.body).ok()?;
            (!next.only_here).then(|| About::Computer {
                id: (*id).to_owned(),
                working: next.working,
                read: next.read,
            })
        }
        ("GET", ["v1", "jobs", id]) => Some(About::Job {
            id: (*id).to_owned(),
            after: asked(&request.query, "after")
                .and_then(|n| n.parse().ok())
                .unwrap_or(0),
            was: asked(&request.query, "was")?.to_owned(),
        }),
        _ => None,
    }
}

/// Whether the reply has nothing the caller does not know already.
fn empty(about: &About, reply: &Response) -> bool {
    let body = &reply.body;
    let none = |v: &Value| v.as_array().is_none_or(Vec::is_empty);
    reply.status == 200
        && match about {
            About::Computer { working, .. } => {
                body["job"].is_null()
                    && body["cancel"] != true
                    && body["want_seats"] != true
                    && none(&body["answers"])
                    && (working.is_none() || body["held"] == true)
            }
            About::Job { was, .. } => {
                none(&body["events"])
                    && body["status"] == was.as_str()
                    && Status::parse(was).is_some_and(|s| !s.is_over())
            }
        }
}

/// What would make the reply another one, read without writing anything.
fn mark<B: Backend>(db: &B, user: &UserId, now: u64, about: &About) -> Option<String> {
    let jobs = Jobs {
        db,
        member: user,
        now,
    };
    Some(match about {
        About::Computer {
            id, working: None, ..
        } => {
            let waiting: Vec<String> = jobs.waiting().ok()?.into_iter().map(|j| j.id).collect();
            let parcel = jobs.workers().ok()?.iter().find(|w| &w.id == id)?.parcel_at;
            format!("{waiting:?} {parcel}")
        }
        About::Computer {
            working: Some(job),
            read,
            ..
        } => {
            let at = jobs.job(job).ok()??;
            let answers = jobs.events(job, *read).ok()?;
            let answers = answers.iter().filter(|e| e.kind == "answer").count();
            format!("{} {} {answers}", at.cancel, at.status.as_str())
        }
        About::Job { id, after, .. } => {
            let at = jobs.job(id).ok()??;
            let said = jobs.events(id, *after).ok()?.len();
            format!("{} {said}", at.status.as_str())
        }
    })
}

fn handle<B: Backend>(db: &B, now: u64, request: &Incoming) -> Response {
    api::handle(
        db,
        now,
        api::Request {
            method: &request.method,
            path: &request.path,
            query: &request.query,
            bearer: request
                .authorization
                .as_deref()
                .and_then(|v| v.strip_prefix("Bearer ")),
            idempotency_key: request.idempotency_key.as_deref(),
            body: &request.body,
        },
    )
}

/// Answers a call that asks to be held. `None` for every other.
pub(crate) async fn answer<B: Backend + 'static>(
    db: &Arc<B>,
    now: u64,
    request: &Incoming,
) -> Option<Response> {
    let seconds = asked(&request.query, "wait")?
        .parse::<u64>()
        .ok()?
        .min(most());
    if seconds == 0 {
        return None;
    }
    let about = Arc::new(about(request)?);
    let request = Arc::new(request.clone());
    let started = Instant::now();
    let until = started + Duration::from_secs(seconds);
    let later = move || now + u64::try_from(started.elapsed().as_millis()).unwrap_or(0);

    // Before anything is read, so that a change made meanwhile is not slept through.
    let mut woken = std::pin::pin!(CHANGED.notified());
    woken.as_mut().enable();
    let (at, what, given) = (db.clone(), about.clone(), request.clone());
    let (user, before, mut reply) = tokio::task::spawn_blocking(move || {
        let token = given.authorization.as_deref();
        let user = token
            .and_then(|v| v.strip_prefix("Bearer "))
            .and_then(|t| at.user_of(t, now).ok().flatten());
        let before = user.as_ref().and_then(|u| mark(&*at, u, now, &what));
        (user, before, handle(&*at, now, &given))
    })
    .await
    .ok()?;

    if empty(&about, &reply)
        && let (Some(user), Some(before)) = (user, before)
    {
        let user = Arc::new(user);
        loop {
            tokio::select! {
                () = &mut woken => {
                    woken.set(CHANGED.notified());
                    woken.as_mut().enable();
                }
                () = tokio::time::sleep(LOOK_AGAIN) => {}
                () = tokio::time::sleep_until(until) => break,
            }
            let (at, what, who, when) = (db.clone(), about.clone(), user.clone(), later());
            let after = tokio::task::spawn_blocking(move || mark(&*at, &who, when, &what))
                .await
                .ok()?;
            if after.as_ref() != Some(&before) {
                break;
            }
        }
        // Once more, held or not: it keeps a working computer's job its own and says what is new.
        let (at, given, when) = (db.clone(), request.clone(), later());
        reply = tokio::task::spawn_blocking(move || handle(&*at, when, &given))
            .await
            .ok()?;
    }
    if reply.status == 200
        && let Value::Object(body) = &mut reply.body
    {
        body.insert("waited".to_owned(), json!(true));
    }
    Some(reply)
}
