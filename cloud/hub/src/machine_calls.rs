//! What a rented machine may ask with its token (`cloud.rs` rents it and gives it one).

use std::sync::Arc;

use reqwest::Method;
use serde_json::json;
use vivianne_projects::jobs::Next;
use vivianne_projects::model::UserId;

use crate::answer::Incoming;
use crate::api::{Request, Response, failure};
use crate::backend::Backend;
use crate::cloud::{MORE, NEARLY, SEAT, TOKEN, for_cloud, sleep, wrong};
use crate::jobs::{Cell, Jobs, Row, cells, one};
use crate::machines::{MINUTE, Machine, Mine};
use crate::outside::part;
use crate::sessions::token_hash;
use crate::signin::SignIns;
use crate::uses::take;

/// What a machine's token opens, and nothing else: its own calls for work, and the jobs it took.
fn machine_call<B: Backend>(
    db: &B,
    now: u64,
    request: &Incoming,
    member: &UserId,
    m: &Machine,
) -> Result<Response, Response> {
    let segments: Vec<&str> = request.path.split('/').filter(|s| !s.is_empty()).collect();
    let no = || failure(403, "that is not for this machine");
    let mut body = request.body.clone();
    match (request.method.as_str(), &segments[..]) {
        ("POST", ["v1", "workers", id, "next"]) if *id == m.id => {
            let mut next: Next = serde_json::from_slice(&body)
                .map_err(|_| failure(400, "the request body is not what this call takes"))?;
            // Said by the machine, but decided here.
            next.cloud = true;
            next.key = None;
            // It has no project of the person's.
            next.projects = next.projects.map(|_| Vec::new());
            "Cloud".clone_into(&mut next.name);
            if let Some(seats) = &mut next.seats {
                seats.retain(|s| s.id == SEAT);
            }
            body = json!(next).to_string().into_bytes();
        }
        ("POST", ["v1", "jobs", job, "events" | "finish"])
        | ("GET", ["v1", "jobs", job, "parts", "in", _, _])
        | ("PUT", ["v1", "jobs", job, "parts", "out", _, _]) => {
            let found = Jobs { db, member, now }.job(job).map_err(wrong)?;
            if found.is_none_or(|j| j.worker != m.id) {
                return Err(no());
            }
        }
        _ => return Err(no()),
    }
    let request = Request {
        method: &request.method,
        path: &request.path,
        query: &request.query,
        bearer: None,
        idempotency_key: None,
        body: &body,
    };
    crate::jobs_api::route(db, member, now, &segments, &request).unwrap_or_else(|| Err(no()))
}

/// Why a machine that says it is done, or what it has, came to nothing. `None`: it did not, or goes on.
fn came_to_nothing<D: Backend>(
    db: &D,
    now: u64,
    request: &Incoming,
    member: &UserId,
    sleeping: bool,
) -> Result<Option<&'static str>, Response> {
    if sleeping {
        let jobs = Jobs { db, member, now };
        let all = jobs.workers().map_err(wrong)?;
        let left = jobs.waiting().map_err(wrong)?;
        // One that came in just now is for the next machine.
        let left = left
            .iter()
            .any(|j| j.updated_at + MINUTE < now && for_cloud(j, &all, now));
        return Ok(left.then_some(
            "The cloud does not have the model this is for, or runs an older Vivianne that cannot take it.",
        ));
    }
    let seats = request
        .path
        .ends_with("/next")
        .then(|| serde_json::from_slice::<Next>(&request.body).ok()?.seats)
        .flatten();
    let none = seats.is_some_and(|s| !s.iter().any(|s| s.id == SEAT && !s.models.is_empty()));
    Ok(none.then_some("Sarvam gave no models for your key. Check the key in the app."))
}

/// Answers a call made with a machine's token. `None` when it was not.
pub(crate) async fn machine<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: &Incoming,
) -> Option<Response> {
    let token = request.authorization.as_deref()?.strip_prefix("Bearer ")?;
    if !token.starts_with(TOKEN) {
        return None;
    }
    let (hash, kept, asked) = (token_hash(token), Arc::clone(db), request.clone());
    let sleeping = (asked.method.as_str(), asked.path.as_str()) == ("POST", "/v1/cloud/sleep");
    let most = sign_ins.cloud().map(|c| c.most());
    let done = tokio::task::spawn_blocking(move || {
        let sql = "SELECT member FROM hub_machines WHERE token = $1 AND state = 'on' AND awake_until > $2";
        let found = one(&*kept, sql, cells![&hash[..], now], Row::text).map_err(wrong)?;
        let member = UserId(found.ok_or_else(|| failure(401, "sign in first"))?);
        let me = Mine {
            db: &*kept,
            me: &member.0,
            now,
        };
        let m = me
            .read()
            .map_err(wrong)?
            .ok_or_else(|| failure(401, "sign in first"))?;
        let why = came_to_nothing(&*kept, now, &asked, &member, sleeping)?;
        if sleeping || why.is_some() {
            return Ok((None, member, Err(why.unwrap_or_default())));
        }
        let reply = machine_call(&*kept, now, &asked, &member, &m)?;
        // A job that still runs keeps it awake, for as long as the day's minutes last.
        let mut longer = Ok(None);
        if let Some(most) = most
            && reply.body["held"] == true
            && m.awake_until.saturating_sub(now) < NEARLY
            && me.lock(&m).map_err(wrong)?
        {
            if take(&*kept, &member, now, "cloud", MORE, most).is_ok() {
                let until = m.awake_until + MORE * MINUTE;
                kept.change(
                    "UPDATE hub_machines SET awake_until = $1 WHERE member = $2 AND id = $3",
                    cells![until, member.0.as_str(), m.id.as_str()],
                )
                .map_err(wrong)?;
                longer = Ok(Some((m.sandbox.clone(), until.saturating_sub(now) / 1000)));
            }
            me.unlock(&m.id).map_err(wrong)?;
        }
        Ok((Some(reply), member, longer))
    });
    let done = done
        .await
        .unwrap_or_else(|_| Err(failure(500, "the request could not be handled")));
    let (reply, member, longer) = match done {
        Ok(done) => done,
        Err(refusal) => return Some(refusal),
    };
    let cloud = sign_ins.cloud();
    if let (Some(cloud), Ok(Some((sandbox, seconds)))) = (&cloud, &longer) {
        let body = json!({ "ttlSeconds": seconds, "extendOnly": true });
        let path = format!("sandboxes/{}", part(sandbox));
        cloud.boat(Method::PATCH, &path, &[], Some(&body)).await;
    }
    if let Some(reply) = reply {
        return Some(reply);
    }
    let cloud = cloud?;
    Some(
        match sleep(db, &cloud, now, member, longer.err().unwrap_or_default()).await {
            Ok(body) => Response { status: 200, body },
            Err(refusal) => refusal,
        },
    )
}
