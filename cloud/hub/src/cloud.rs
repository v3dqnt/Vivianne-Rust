//! A machine in the cloud that does a person's jobs while none of their computers is on: `/v1/cloud`. The service rents
//! it from Boat with its own key, for minutes a person has left today, and only while a job is waiting that it could do.
//!
//! What it is trusted with is little: a token that ends with it and reaches only the jobs it took, and the person's
//! Sarvam key. The person's sign-in, the service's own keys and `HUB_KEYS_SECRET` never go there. Nothing runs in the
//! background here, so each call to `wake` takes the next step and says how far it is; the phone asks again.

use std::sync::Arc;

use reqwest::Method;
use serde_json::{Value, json};
use vivianne_projects::jobs::{Next, Order, offers};
use vivianne_projects::model::UserId;

use crate::answer::Incoming;
use crate::api::{Request, Response, failure, refused};
use crate::backend::Backend;
use crate::jobs::{Cell, Job, Jobs, Row, cells, one};
use crate::keys::{Vault, kept};
use crate::machines::{MINUTE, Machine, Mine};
use crate::outside::{Outside, part};
use crate::page_answer::blocking;
use crate::sessions::{random_hex, token_hash};
use crate::signin::SignIns;
use crate::uses::{Most, take};

const ADDRESS: &str = "https://boat.dev/api/v1/";
const TOKEN: &str = "vivw_";
/// The one kind of job it does: the key for it is the one the account keeps.
const SEAT: &str = "sarvam";
/// Rented at once. What is left when it goes to sleep is given back.
const AT_ONCE: u64 = 30;
/// More, for a job that still runs when less than [`NEARLY`] is left.
const MORE: u64 = 15;
const NEARLY: u64 = 10 * MINUTE;
/// How long a step may take before the machine is given up.
const TOO_LONG: u64 = 5 * MINUTE;
/// What a day allows, when the operator does not say. At Boat's price of 2026 everybody's comes to less than a dollar.
const A_DAY: Most = Most { each: 60, all: 600 };

pub struct Cloud {
    boat: Outside,
    /// The saved snapshot with `viv` in it.
    template: String,
    /// This service, for one that is not the hosted one.
    here: Option<String>,
    most: Most,
}

impl std::fmt::Debug for Cloud {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cloud")
    }
}

impl Cloud {
    /// `minutes` is what a day allows one person and everybody: `60/600`.
    ///
    /// # Errors
    /// One of them is not what it should be.
    pub fn new(key: &str, template: &str, minutes: Option<&str>) -> Result<Self, String> {
        Self::at(ADDRESS, key, template, minutes)
    }

    pub(crate) fn at(
        address: &str,
        key: &str,
        template: &str,
        minutes: Option<&str>,
    ) -> Result<Self, String> {
        let most = match minutes {
            None => A_DAY,
            Some(text) => text
                .split_once('/')
                .and_then(|(each, all)| {
                    Some(Most {
                        each: each.trim().parse().ok()?,
                        all: all.trim().parse().ok()?,
                    })
                })
                .ok_or("HUB_CLOUD_MINUTES is a day's minutes for one person and for all: 60/600")?,
        };
        let template = template.trim();
        if template.is_empty() || part(template) != template {
            return Err("HUB_BOAT_TEMPLATE is the name of a saved snapshot".to_owned());
        }
        Ok(Self {
            boat: Outside::new(address, "authorization", &format!("Bearer {}", key.trim()))?,
            template: template.to_owned(),
            here: None,
            most,
        })
    }

    /// The address this service is reached at, for a machine to call.
    #[must_use]
    pub fn reached_at(mut self, here: &str) -> Self {
        self.here = Some(here.trim().to_owned());
        self
    }
}

fn wrong(e: vivianne_projects::store::StoreError) -> Response {
    refused(&e.into())
}

/// Whether the cloud may do it: it is waiting, it is not a conversation on a computer, and none that is on could.
fn for_cloud(job: &Job, all: &[crate::jobs::Worker], now: u64) -> bool {
    job.seat == SEAT
        && serde_json::from_str::<Order>(&job.order)
            .is_ok_and(|o| o.thread.is_none() && o.worker.is_none())
        && !all
            .iter()
            .any(|w| !w.cloud && w.live(now) && offers(&w.seats, &job.seat, &job.model))
}

fn said(state: &str, why: &str) -> Value {
    json!({ "state": state, "why": why })
}

enum Step {
    Said(Value),
    Do(Machine, Option<String>),
}

/// Looks where it stands and, if there is a step to take, takes the lock for it.
fn look<D: Backend>(
    db: &D,
    cloud: &Cloud,
    vault: Option<&Vault>,
    member: &UserId,
    now: u64,
) -> Result<Step, Response> {
    let (me, jobs) = (
        Mine {
            db,
            me: &member.0,
            now,
        },
        Jobs { db, member, now },
    );
    let had = me.read().map_err(wrong)?.filter(|m| m.state != "off");
    if let Some(m) = had {
        if m.awake_until <= now {
            me.off(&m.id, "")?;
        } else {
            let live = jobs.workers().map_err(wrong)?;
            if m.state == "on" && live.iter().any(|w| w.id == m.id && w.live(now)) {
                return Ok(Step::Said(said("on", "")));
            }
            if now.saturating_sub(m.since) > TOO_LONG {
                let why = "The cloud machine did not start.";
                me.off(&m.id, why)?;
                return Ok(Step::Do(
                    Machine {
                        state: "off".to_owned(),
                        why: why.to_owned(),
                        ..m
                    },
                    None,
                ));
            }
            if m.state == "on" || !me.lock(&m).map_err(wrong)? {
                return Ok(Step::Said(said("starting", "")));
            }
            let key = key(db, vault, member)?;
            return Ok(Step::Do(m, key));
        }
    }
    jobs.end_lost().map_err(wrong)?;
    let all = jobs.workers().map_err(wrong)?;
    if !jobs
        .waiting()
        .map_err(wrong)?
        .iter()
        .any(|j| for_cloud(j, &all, now))
    {
        return Ok(Step::Said(said(
            "off",
            "Nothing is waiting that only the cloud could do.",
        )));
    }
    let Some(key) = key(db, vault, member)? else {
        return Ok(Step::Said(said(
            "off",
            "It needs your Sarvam key. Add it in the app first.",
        )));
    };
    let id = format!("cloud-{}", random_hex(16).map_err(wrong)?);
    let awake_until = now + AT_ONCE * MINUTE;
    if !me.begin(&id, awake_until).map_err(wrong)? {
        return Ok(Step::Said(said("starting", "")));
    }
    if let Err(refusal) = take(db, member, now, "cloud", AT_ONCE, cloud.most) {
        // Nothing was counted, so nothing is given back.
        let sql =
            "UPDATE hub_machines SET state = 'off', lock_until = 0 WHERE member = $1 AND id = $2";
        db.change(sql, cells![member.0.as_str(), id.as_str()])
            .map_err(wrong)?;
        return Err(refusal);
    }
    let new = Machine {
        id,
        sandbox: String::new(),
        state: "making".to_owned(),
        why: String::new(),
        since: now,
        awake_until,
    };
    Ok(Step::Do(new, Some(key)))
}

fn key<D: Backend>(
    db: &D,
    vault: Option<&Vault>,
    member: &UserId,
) -> Result<Option<String>, Response> {
    vault.map_or(Ok(None), |vault| {
        kept(db, vault, member, SEAT).map(|(_, key)| key)
    })
}

/// What came of asking Boat.
enum Came {
    Yes(Value),
    /// Ask the same again: nobody knows, or it is not ready.
    Again,
    No(u16),
}

impl Cloud {
    async fn boat(
        &self,
        method: Method,
        path: &str,
        headers: &[(&'static str, &str)],
        body: Option<&Value>,
    ) -> Came {
        let Ok((status, said)) = self.boat.ask(method, path, headers, body).await else {
            return Came::Again;
        };
        let text = if status == 409 {
            said.to_string()
        } else {
            String::new()
        };
        match status {
            200..=299 => Came::Yes(said),
            500.. | 429 => Came::Again,
            409 if text.contains("idempotency_in_progress") || text.contains("boat_starting") => {
                Came::Again
            }
            _ => {
                eprintln!(
                    "viv-hub: Boat refused {path_kind} ({status})",
                    path_kind = path.split('/').count()
                );
                Came::No(status)
            }
        }
    }

    async fn make(&self, m: &Machine) -> Came {
        let body = json!({
            "from": self.template,
            // None of the operator's own secrets, no copy of its disk, no record of what was typed or printed.
            "noEnv": true, "snapshots": false, "monitoring": false, "visibility": "private",
            // Whatever becomes of this service, it stops by itself.
            "ttlSeconds": AT_ONCE * 60,
            "name": m.id, "labels": { "app": "vivianne" },
        });
        let once = [("idempotency-key", m.id.as_str())];
        self.boat(Method::POST, "sandboxes", &once, Some(&body))
            .await
    }

    async fn destroy(&self, sandbox: &str) {
        if !sandbox.is_empty() {
            let path = format!("sandboxes/{}", part(sandbox));
            let sure = [("x-ascii-confirm-delete", sandbox)];
            // One that could not be deleted stops when its time is up, and keeps nothing.
            self.boat(Method::DELETE, &path, &sure, None).await;
        }
    }

    async fn work(&self, m: &Machine, token: &str, key: &str) -> Came {
        let setup =
            json!({ "worker": m.id, "token": token, "address": self.here, "keys": { SEAT: key } });
        let body = json!({
            "command": "viv work --cloud --setup", "detached": true,
            // Not in the command, its environment or its history.
            "stdin": setup.to_string(),
        });
        let path = format!("sandboxes/{}/commands", part(&m.sandbox));
        self.boat(Method::POST, &path, &[], Some(&body)).await
    }
}

type Change<B> = Box<dyn FnOnce(&Mine<'_, B>) -> Result<bool, Response> + Send>;

async fn wake<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    cloud: &Arc<Cloud>,
    now: u64,
    request: &Incoming,
) -> Result<Value, Response> {
    let (c, vault) = (Arc::clone(cloud), sign_ins.vault());
    let step = blocking(db, now, request, move |projects, call| {
        look(projects.store, &c, vault.as_deref(), &call.user, call.now)
    });
    let (m, key) = match step.await? {
        Step::Said(value) => return Ok(value),
        Step::Do(m, key) => (m, key),
    };
    // What the step comes to is written by whoever asked for it.
    let write = |work: Change<B>| {
        blocking(db, now, request, move |projects, call| {
            work(&Mine {
                db: projects.store,
                me: &call.user.0,
                now: call.now,
            })
        })
    };
    let over = async |why: &'static str| {
        let id = m.id.clone();
        write(Box::new(move |me| me.off(&id, why))).await?;
        cloud.destroy(&m.sandbox).await;
        Ok(said("off", why))
    };
    let later = async || {
        let id = m.id.clone();
        write(Box::new(move |me| {
            me.unlock(&id).map(|()| true).map_err(wrong)
        }))
        .await?;
        Ok(said("starting", ""))
    };
    match m.state.as_str() {
        "off" => {
            cloud.destroy(&m.sandbox).await;
            Ok(said("off", &m.why))
        }
        "making" => match cloud.make(&m).await {
            Came::Again => later().await,
            Came::No(402 | 403) => {
                over("The cloud has no room now. It works on your computer.").await
            }
            Came::No(_) => over("The cloud machine could not be started.").await,
            Came::Yes(made) => {
                let Some(sandbox) = made["sandbox"]["id"].as_str().map(str::to_owned) else {
                    return over("The cloud machine could not be started.").await;
                };
                let (now_m, rented) = (m.clone(), sandbox.clone());
                let kept = write(Box::new(move |me| {
                    me.go_on(&now_m, "starting", &rented, &[]).map_err(wrong)
                }));
                if !kept.await? {
                    cloud.destroy(&sandbox).await;
                    return Ok(said("off", ""));
                }
                Ok(said("starting", ""))
            }
        },
        _ => {
            let path = format!("sandboxes/{}", part(&m.sandbox));
            let state = match cloud.boat(Method::GET, &path, &[], None).await {
                Came::Again => return later().await,
                Came::No(_) => return over("The cloud machine went away.").await,
                Came::Yes(found) => found["sandbox"]["state"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            };
            match state.as_str() {
                "ready" | "idle" | "running" => {}
                "error" | "cancelled" | "archiving" | "archived" => {
                    return over("The cloud machine went away.").await;
                }
                _ => return later().await,
            }
            let Some(key) = key else {
                return over("It needs your Sarvam key. Add it in the app first.").await;
            };
            let token = format!("{TOKEN}{}", random_hex(32).map_err(wrong)?);
            // Written first: it may call before the answer that it was started is back here.
            let (now_m, hash) = (m.clone(), token_hash(&token));
            let kept = write(Box::new(move |me| {
                me.go_on(&now_m, "on", &now_m.sandbox, &hash).map_err(wrong)
            }));
            if !kept.await? {
                return Ok(said("off", ""));
            }
            match cloud.work(&m, &token, &key).await {
                // It may run: whether it calls says so.
                Came::Yes(_) | Came::Again => Ok(said("starting", "")),
                Came::No(_) => over("The cloud machine could not be started.").await,
            }
        }
    }
}

/// Puts `member`'s machine to sleep, for them or for itself.
async fn sleep<B: Backend + 'static>(
    db: &Arc<B>,
    cloud: &Cloud,
    now: u64,
    member: UserId,
) -> Result<Value, Response> {
    let db = Arc::clone(db);
    let had = tokio::task::spawn_blocking(move || {
        let me = Mine {
            db: &*db,
            me: &member.0,
            now,
        };
        let Some(m) = me.read().map_err(wrong)? else {
            return Ok(None);
        };
        Ok(me.off(&m.id, "")?.then_some(m.sandbox))
    });
    let had = had
        .await
        .map_err(|_| failure(500, "the request could not be handled"))??;
    if let Some(sandbox) = had {
        cloud.destroy(&sandbox).await;
    }
    Ok(said("off", ""))
}

pub(crate) async fn answer<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: &Incoming,
) -> Option<Response> {
    let asked = (request.method.as_str(), request.path.as_str());
    if !matches!(
        asked,
        ("GET", "/v1/cloud") | ("POST", "/v1/cloud/wake" | "/v1/cloud/sleep")
    ) {
        return None;
    }
    if asked.0 == "GET" {
        // Whether work may be meant for it: there are machines, and the key for the work.
        let (on, vault) = (sign_ins.cloud().is_some(), sign_ins.vault());
        let ready = blocking(db, now, request, move |projects, call| {
            Ok(on && key(projects.store, vault.as_deref(), &call.user)?.is_some())
        });
        return Some(match ready.await {
            Ok(ready) => Response {
                status: 200,
                body: json!({ "ready": ready }),
            },
            Err(refusal) => refusal,
        });
    }
    let done = async {
        let member = blocking(db, now, request, |_, call| Ok(call.user.clone())).await?;
        let cloud = sign_ins
            .cloud()
            .ok_or_else(|| failure(503, "this service has no cloud machines yet"))?;
        if request.path.ends_with("wake") {
            wake(db, sign_ins, &cloud, now, request).await
        } else {
            sleep(db, &cloud, now, member).await
        }
    };
    Some(match done.await {
        Ok(body) => Response { status: 200, body },
        Err(refusal) => refusal,
    })
}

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
    let most = sign_ins.cloud().map(|c| c.most);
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
        if sleeping {
            return Ok((None, member, None));
        }
        let reply = machine_call(&*kept, now, &asked, &member, &m)?;
        // A job that still runs keeps it awake, for as long as the day's minutes last.
        let mut longer = None;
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
                longer = Some((m.sandbox.clone(), until.saturating_sub(now) / 1000));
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
    if let (Some(cloud), Some((sandbox, seconds))) = (&cloud, longer) {
        let body = json!({ "ttlSeconds": seconds, "extendOnly": true });
        let path = format!("sandboxes/{}", part(&sandbox));
        cloud.boat(Method::PATCH, &path, &[], Some(&body)).await;
    }
    if let Some(reply) = reply {
        return Some(reply);
    }
    let cloud = cloud?;
    Some(match sleep(db, &cloud, now, member).await {
        Ok(body) => Response { status: 200, body },
        Err(refusal) => refusal,
    })
}
