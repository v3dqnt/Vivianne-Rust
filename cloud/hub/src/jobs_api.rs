//! The calls for jobs (see `jobs`). Every one needs a sign-in and reaches only the caller's own. The service checks
//! sizes and turns; whether an order or an answer is really the person's is the worker's to check, against the keys of
//! the person's devices (see `devices`).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use vivianne_projects::jobs::{
    Answer, FIND, Finish, Folder, KIND, Kind, LEVELS, MODE, MOST_EVENT, MOST_FILE_BYTES,
    MOST_FILES, MOST_ORDER, MOST_PROJECTS, NewEvent, NewJob, Next, NextReply, Order, PART_BYTES,
    PROJECT, Part, Place, SERVICE_TAKES, Signed, Status, THINKING, keeps, offers, parts_of,
};
use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

use crate::api::{Request, Response, body, failure, refused};
use crate::backend::Backend;
use crate::cloud::SEAT;
use crate::jobs::{
    Job, Jobs, MOST_EVENT_BYTES, MOST_EVENTS, MOST_JOBS, MOST_KEPT_BYTES, MOST_WORKERS, Offer,
    Worker,
};
use crate::threads::plain_id;

type Done = Result<Response, Response>;
const MOST_PARCEL: usize = 32 * 1024;

fn stored<T>(r: Stored<T>) -> Result<T, Response> {
    r.map_err(|e| refused(&e.into()))
}

fn ok(body: Value) -> Response {
    Response { status: 200, body }
}

fn missing() -> Response {
    failure(404, "no such job")
}

fn lost() -> Response {
    failure(409, "this job is not yours any more")
}

/// Text a database takes and a screen shows: no control characters, and short.
fn plain(text: &str, most: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(most)
        .collect()
}

fn hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn number(text: &str) -> Result<u64, Response> {
    text.parse()
        .map_err(|_| failure(400, "that is not a part of a file"))
}

/// What a worker offers after this call. What it knows is what this call says: one put back to an older version says
/// nothing, and is trusted with nothing new at once.
fn offered(had: Offer, next: &Next) -> Offer {
    let supports: Vec<String> = next
        .supports
        .iter()
        .take(16)
        .map(|s| plain(s, 30))
        .collect();
    let projects = match &next.projects {
        Some(list) => Some(
            list.iter()
                .filter(|f| plain_id(&f.id))
                .take(MOST_PROJECTS)
                .map(|f| Folder {
                    id: f.id.clone(),
                    name: plain(&f.name, 60),
                })
                .collect(),
        ),
        None => had.projects.filter(|_| !supports.is_empty()),
    };
    Offer {
        seats: next.seats.clone().unwrap_or(had.seats),
        supports,
        projects,
    }
}

/// Whether a computer of theirs that is on could do it.
pub(crate) fn at_home(order: &Order, job: &Job, all: &[Worker], now: u64) -> bool {
    all.iter().any(|w| {
        !w.cloud
            && w.live(now)
            && offers(&w.offer.seats, &job.seat, &job.model)
            && order.beyond(&w.offer.supports).is_none()
    })
}

pub(crate) fn route<B: Backend>(
    db: &B,
    user: &UserId,
    now: u64,
    segments: &[&str],
    request: &Request<'_>,
) -> Option<Done> {
    if !matches!(segments, ["v1", "jobs" | "workers", ..]) {
        return None;
    }
    let calls = Calls(Jobs {
        db,
        member: user,
        now,
    });
    Some(match (request.method, &segments[1..]) {
        ("GET", ["workers"]) => calls.workers(),
        ("POST", ["workers", id, "next"]) => body(request).and_then(|b| calls.next(id, &b)),
        ("PUT", ["workers", id, "parcel"]) => body(request).and_then(|b| calls.put_parcel(id, &b)),
        ("GET", ["workers", id, "parcel"]) => calls.parcel(id),
        ("DELETE", ["workers", id]) => calls.forget(id),
        ("GET", ["jobs"]) => calls.list(),
        ("POST", ["jobs"]) => body(request).and_then(|b| calls.create(b)),
        ("GET", ["jobs", id]) => calls.read(id, request.query),
        ("POST", ["jobs", id, "submit"]) => calls.submit(id),
        ("POST", ["jobs", id, "cancel"]) => calls.cancel(id),
        ("POST", ["jobs", id, "answer"]) => body(request).and_then(|b| calls.answer(id, &b)),
        ("POST", ["jobs", id, "events"]) => body(request).and_then(|b| calls.say(id, &b)),
        ("POST", ["jobs", id, "finish"]) => body(request).and_then(|b| calls.finish(id, &b)),
        ("PUT", ["jobs", id, "parts", dir @ ("in" | "out"), file, part]) => {
            body(request).and_then(|b| calls.put_part(id, dir, number(file)?, number(part)?, &b))
        }
        ("GET", ["jobs", id, "parts", dir @ ("in" | "out"), file, part]) => {
            number(file).and_then(|file| calls.part(id, dir, file, number(part)?))
        }
        _ => return None,
    })
}

#[derive(Deserialize)]
struct Parcel {
    /// The key it was sealed to.
    key: String,
    body: String,
}

struct Calls<'a, B>(Jobs<'a, B>);

fn shown(job: &Job) -> Value {
    json!({ "id": job.id, "chat": job.chat, "status": job.status, "error": job.error, "seat": job.seat,
        "model": job.model, "worker": job.worker, "created_at": job.created_at, "updated_at": job.updated_at })
}

impl<B: Backend> Calls<'_, B> {
    fn find(&self, id: &str) -> Result<Job, Response> {
        stored(self.0.job(id))?.ok_or_else(missing)
    }

    /// The job, if `lease` still has it.
    fn held(&self, id: &str, lease: &str) -> Result<Job, Response> {
        if stored(self.0.hold(id, lease))? {
            self.find(id)
        } else {
            Err(lost())
        }
    }

    fn workers(&self) -> Done {
        let all: Vec<Value> = stored(self.0.workers())?
            .into_iter()
            .map(|w| {
                json!({ "id": w.id, "name": w.name, "cloud": w.cloud, "live": w.live(self.0.now),
                    "seen_at": w.seen_at, "seats": w.offer.seats, "key": w.key, "has_keys": w.parcel_at > 0,
                    "supports": w.offer.supports, "projects": w.offer.projects.unwrap_or_default() })
            })
            .collect();
        Ok(ok(json!({ "workers": all, "takes": SERVICE_TAKES })))
    }

    fn next(&self, id: &str, next: &Next) -> Done {
        if !plain_id(id) || !hex(&next.lease, 32) {
            return Err(failure(400, "that is not a worker"));
        }
        let before = stored(self.0.workers())?;
        if before.len() >= MOST_WORKERS && !before.iter().any(|w| w.id == id) {
            return Err(failure(413, "too many computers; remove one first"));
        }
        stored(self.0.see(id, &plain(&next.name, 60), next.cloud))?;
        let had = before
            .iter()
            .find(|w| w.id == id)
            .map(|w| w.offer.clone())
            .unwrap_or_default();
        let offer = offered(had.clone(), next);
        if offer != had {
            stored(self.0.set_offer(id, &offer))?;
        }
        if let Some(key) = &next.key {
            stored(self.0.set_key(id, &plain(key, 100)))?;
        }
        stored(self.0.end_lost())?;
        let all = stored(self.0.workers())?;
        let me = all.iter().find(|w| w.id == id).ok_or_else(missing)?;
        let mut reply = NextReply {
            want_seats: me.offer.seats.is_empty()
                || (!me.offer.supports.is_empty() && me.offer.projects.is_none()),
            takes: SERVICE_TAKES.map(str::to_owned).to_vec(),
            parcel_at: me.parcel_at,
            ..NextReply::default()
        };
        if let Some(working) = &next.working {
            reply.held = stored(self.0.hold(working, &next.lease))?;
            if reply.held {
                reply.cancel = self.find(working)?.cancel;
                reply.answers = stored(self.0.events(working, next.read))?
                    .into_iter()
                    .filter(|e| e.kind == "answer")
                    .collect();
            }
        } else if !next.only_here {
            reply.job = self.take(&next.lease, next.cloud, me, &all)?;
        }
        if reply.job.is_some() || !reply.answers.is_empty() {
            reply.devices = stored(crate::devices::all(self.0.db, self.0.member))?;
        }
        Ok(ok(json!(reply)))
    }

    fn take(
        &self,
        lease: &str,
        cloud: bool,
        me: &Worker,
        all: &[Worker],
    ) -> Result<Option<NewJob>, Response> {
        let id = me.id.as_str();
        // Given before, and the answer that said so was lost.
        let given = stored(self.0.all())?
            .into_iter()
            .find(|j| j.status == Status::Running && j.worker == id && j.lease == lease);
        if let Some(j) = given {
            stored(self.0.hold(&j.id, lease))?;
            return Ok(Some(NewJob {
                order: j.order,
                mac: j.mac,
            }));
        }
        for j in stored(self.0.waiting())? {
            // One that goes on with a conversation on a computer is for that computer, and never for the cloud.
            let Ok(order) = serde_json::from_str::<Order>(&j.order) else {
                continue;
            };
            if order.worker.as_ref().is_some_and(|only| only != id)
                || (cloud && order.thread.is_some())
                // Where the person said, and only by one that will not get it wrong.
                || order.place == Some(if cloud { Place::Pc } else { Place::Cloud })
                || order.beyond(&me.offer.supports).is_some()
            {
                continue;
            }
            // Unless asked for, the cloud does only what no computer of theirs that is on could do.
            let at_home = cloud && order.place.is_none() && at_home(&order, &j, all, self.0.now);
            // A conversation of its own goes on with the model it is on there, listed or not, unless it is to switch.
            let kept = order.thread.is_some() && !order.switch_model;
            let held = |mode| kept || keeps(&me.offer.seats, &j.seat, &j.model, mode);
            if !at_home
                && order.mode.is_none_or(held)
                && (kept || offers(&me.offer.seats, &j.seat, &j.model))
                && stored(self.0.claim(&j.id, id, lease))?
            {
                return Ok(Some(NewJob {
                    order: j.order,
                    mac: j.mac,
                }));
            }
        }
        Ok(None)
    }

    fn put_parcel(&self, id: &str, parcel: &Parcel) -> Done {
        let sealed = STANDARD
            .decode(&parcel.body)
            .ok()
            .filter(|b| !b.is_empty() && b.len() <= MOST_PARCEL)
            .ok_or_else(|| failure(400, "that is not a sealed parcel"))?;
        if parcel.key.is_empty() || !stored(self.0.put_parcel(id, &parcel.key, &sealed))? {
            return Err(failure(409, "that machine has another key now"));
        }
        Ok(ok(json!({})))
    }

    fn parcel(&self, id: &str) -> Done {
        let sealed =
            stored(self.0.parcel(id))?.ok_or_else(|| failure(404, "nothing is waiting"))?;
        Ok(ok(json!({ "body": STANDARD.encode(sealed) })))
    }

    fn forget(&self, id: &str) -> Done {
        if stored(self.0.forget(id))? {
            Ok(ok(json!({})))
        } else {
            Err(failure(404, "no such computer"))
        }
    }

    fn list(&self) -> Done {
        stored(self.0.end_lost())?;
        stored(self.0.tidy())?;
        let all: Vec<Value> = stored(self.0.all())?.iter().map(shown).collect();
        Ok(ok(json!({ "jobs": all })))
    }

    fn create(&self, new: NewJob) -> Done {
        if new.order.len() > MOST_ORDER {
            return Err(failure(413, "that message is too long"));
        }
        let order: Order =
            serde_json::from_str(&new.order).map_err(|_| failure(400, "that is not a job"))?;
        let names = [&order.id, &order.chat];
        let one = [&order.thread, &order.worker];
        if !names.iter().all(|id| plain_id(id))
            || !one
                .iter()
                .all(|id| id.as_ref().is_none_or(|id| plain_id(id)))
            || Signed::read(&new.mac).is_none()
        {
            return Err(failure(400, "that is not a job"));
        }
        self.asked_well(&order)?;
        let size: u64 = order.files.iter().fold(0, |n, f| n.saturating_add(f.size));
        if order.files.len() > MOST_FILES || size > MOST_FILE_BYTES {
            return Err(failure(413, "at most 10 files, 20 MB together"));
        }
        if let Some(had) = stored(self.0.job(&order.id))? {
            return if had.order == new.order {
                Ok(ok(shown(&had)))
            } else {
                Err(failure(409, "that job exists already"))
            };
        }
        stored(self.0.tidy())?;
        if stored(self.0.all())?.len() as u64 >= MOST_JOBS
            || stored(self.0.kept())?.saturating_add(size) > MOST_KEPT_BYTES
        {
            return Err(failure(413, "too much is kept already; try again later"));
        }
        let job = Job {
            parts: order.files.iter().map(|f| parts_of(f.size)).sum(),
            id: order.id,
            chat: order.chat,
            seat: plain(&order.seat, 200),
            model: plain(&order.model, 200),
            order: new.order,
            mac: new.mac,
            status: Status::Uploading,
            worker: String::new(),
            lease: String::new(),
            cancel: false,
            error: String::new(),
            created_at: self.0.now,
            updated_at: self.0.now,
        };
        stored(self.0.add(&job))?;
        Ok(ok(shown(&self.find(&job.id)?)))
    }

    /// Refuses, in words the person reads, what would only wait for ever or run somewhere they did not mean.
    fn asked_well(&self, order: &Order) -> Result<(), Response> {
        if order.project.as_ref().is_some_and(|p| !plain_id(p))
            || order
                .thinking
                .as_deref()
                .is_some_and(|l| !LEVELS.contains(&l))
            || order
                .title
                .as_deref()
                .is_some_and(|t| t.chars().count() > 200)
        {
            return Err(failure(400, "that is not a job"));
        }
        if order.kind == Some(Kind::Superbot) && (order.project.is_some() || order.thread.is_some())
        {
            return Err(failure(
                400,
                "work for the Superbot section belongs to no project",
            ));
        }
        if order.find
            && (order.project.is_some()
                || order.thread.is_some()
                || order.kind == Some(Kind::Superbot))
        {
            return Err(failure(400, "that place is already said"));
        }
        if order.find && order.worker.is_none() {
            return Err(failure(400, "say which computer is to find it"));
        }
        if order.place == Some(Place::Cloud) {
            if order.find {
                return Err(failure(
                    409,
                    "A cloud machine has none of your projects. Ask for this to be done on your computer.",
                ));
            }
            if order.project.is_some() {
                return Err(failure(
                    409,
                    "A cloud machine does not have that project's repository, so it cannot work on it. Ask for this to be done on your computer.",
                ));
            }
            if order.thread.is_some() || order.worker.is_some() {
                return Err(failure(
                    409,
                    "That is on your computer, so the cloud cannot go on with it.",
                ));
            }
            if order.seat != SEAT {
                return Err(failure(409, "A cloud machine runs only Sarvam's models."));
            }
        }
        // A project is one computer's: which, has to be said.
        if order.project.is_some() && order.worker.is_none() {
            return Err(failure(400, "say which computer that project is on"));
        }
        let named = stored(self.0.workers())?
            .into_iter()
            .find(|w| order.worker.as_deref() == Some(w.id.as_str()));
        if let Some(w) = &named
            && let Some(what) = order.beyond(&w.offer.supports)
        {
            let what = match what {
                PROJECT => "choose a project",
                MODE => "set the mode",
                KIND => "take that sort of work",
                FIND => "find where work belongs",
                THINKING => "set how much it thinks",
                _ => "change a conversation's model",
            };
            let words = format!(
                "Update Vivianne on {} first: it cannot {what} from here yet.",
                w.name
            );
            return Err(failure(409, &words));
        }
        // A conversation that keeps its model is judged by the computer, which knows which that is.
        if let (Some(w), Some(mode)) = (&named, order.mode)
            && (order.thread.is_none() || order.switch_model)
            && !keeps(&w.offer.seats, &order.seat, &order.model, mode)
        {
            let words = format!("{} cannot be held to that mode on {}.", order.model, w.name);
            return Err(failure(409, &words));
        }
        Ok(())
    }

    fn read(&self, id: &str, query: &str) -> Done {
        stored(self.0.end_lost())?;
        let job = self.find(id)?;
        let after = query
            .split('&')
            .find_map(|p| p.strip_prefix("after="))
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let mut reply = shown(&job);
        reply["order"] = Value::String(job.order);
        reply["events"] = json!(stored(self.0.events(id, after))?);
        Ok(ok(reply))
    }

    fn submit(&self, id: &str) -> Done {
        let job = self.find(id)?;
        if job.status == Status::Uploading {
            if stored(self.0.parts(id, "in"))?.0 != job.parts {
                return Err(failure(409, "some of the files have not arrived"));
            }
            stored(self.0.turn(id, Status::Uploading, Status::Queued))?;
        }
        Ok(ok(shown(&self.find(id)?)))
    }

    fn cancel(&self, id: &str) -> Done {
        self.find(id)?;
        if !stored(self.0.turn(id, Status::Uploading, Status::Cancelled))?
            && !stored(self.0.turn(id, Status::Queued, Status::Cancelled))?
        {
            stored(self.0.ask_to_stop(id))?;
        }
        Ok(ok(shown(&self.find(id)?)))
    }

    fn answer(&self, id: &str, answer: &Answer) -> Done {
        if !plain_id(&answer.ask)
            || Signed::read(&answer.mac).is_none()
            || !matches!(answer.say.as_str(), "allow" | "always" | "refuse")
        {
            return Err(failure(400, "that is not an answer"));
        }
        let open = self.find(id)?.status == Status::Running
            && stored(self.0.said(id, &format!("ask:{}", answer.ask)))?;
        let mark = format!("answer:{}", answer.ask);
        if !open || !stored(self.0.say(id, &mark, "answer", &json!(answer).to_string()))? {
            return Err(failure(409, "that question is no longer open"));
        }
        Ok(ok(json!({})))
    }

    fn say(&self, id: &str, new: &NewEvent) -> Done {
        let body = new.body.to_string();
        if !matches!(
            new.kind.as_str(),
            "text" | "step" | "ask" | "file" | "note" | "place" | "coding"
        ) || new.mark.is_empty()
            || new.mark.len() > 100
            || plain(&new.mark, 100) != new.mark
        {
            return Err(failure(400, "that is not an event"));
        }
        self.held(id, &new.lease)?;
        let (count, bytes) = stored(self.0.talk(id))?;
        if body.len() > MOST_EVENT
            || count >= MOST_EVENTS
            || bytes + body.len() as u64 > MOST_EVENT_BYTES
        {
            return Err(failure(413, "this job has said too much"));
        }
        stored(self.0.say(id, &new.mark, &new.kind, &body))?;
        Ok(ok(json!({})))
    }

    fn finish(&self, id: &str, end: &Finish) -> Done {
        if !end.status.is_over() {
            return Err(failure(400, "that is not an end"));
        }
        // Told before, and the answer was lost.
        let job = self.find(id)?;
        if job.lease == end.lease && job.status == end.status {
            return Ok(ok(json!({})));
        }
        if end.status == Status::Done && stored(self.0.parts(id, "out"))?.0 != end.parts {
            return Err(failure(409, "some of the files have not arrived"));
        }
        if !stored(
            self.0
                .finish(id, &end.lease, end.status, &plain(&end.error, 500)),
        )? {
            return Err(lost());
        }
        stored(self.0.tidy())?;
        Ok(ok(json!({})))
    }

    fn put_part(&self, id: &str, dir: &str, file: u64, part: u64, new: &Part) -> Done {
        if file >= MOST_FILES as u64 || part >= parts_of(MOST_FILE_BYTES) {
            return Err(failure(400, "that is not a part of a file"));
        }
        if dir == "in" {
            if self.find(id)?.status != Status::Uploading {
                return Err(failure(409, "this job was sent already"));
            }
        } else {
            self.held(id, new.lease.as_deref().unwrap_or_default())?;
        }
        let bytes = STANDARD
            .decode(&new.body)
            .map_err(|_| failure(400, "that is not a part of a file"))?;
        let there = stored(self.0.part(id, dir, file, part))?.map_or(0, |b| b.len() as u64);
        let more = (bytes.len() as u64).saturating_sub(there);
        if bytes.len() > PART_BYTES
            || stored(self.0.parts(id, dir))?.1 + more > MOST_FILE_BYTES
            || stored(self.0.kept())? + more > MOST_KEPT_BYTES
        {
            return Err(failure(413, "the files are too large"));
        }
        stored(self.0.put_part(id, dir, file, part, &bytes))?;
        Ok(ok(json!({})))
    }

    fn part(&self, id: &str, dir: &str, file: u64, part: u64) -> Done {
        let bytes = stored(self.0.part(id, dir, file, part))?
            .ok_or_else(|| failure(404, "that file is not here any more"))?;
        Ok(ok(json!({ "body": STANDARD.encode(bytes) })))
    }
}
