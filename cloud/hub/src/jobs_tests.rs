//! Jobs over the calls: who may take one and when, what a lost worker leaves, and that nothing half sent is done.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::api::{Request, Response, handle};
use crate::backend::Backend;
use crate::sqlite::Database;

const LEASE: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "ffffffffffffffffffffffffffffffff";

/// What the service looks at: the shape of a signature, not whose it is.
fn signed(letter: &str) -> String {
    format!("phone-1.{}", letter.repeat(128))
}

struct Hub<B> {
    db: B,
    token: String,
}

impl<B: Backend> Hub<B> {
    fn new(db: B) -> Self {
        let token = db
            .issue_token(&"ada".into(), 0, u64::from(u32::MAX))
            .expect("issued");
        Self { db, token }
    }
    fn call(&self, at: u64, method: &str, path: &str, body: &Value) -> Response {
        self.call_as(&self.token, at, method, path, body)
    }
    fn call_as(&self, token: &str, at: u64, method: &str, path: &str, body: &Value) -> Response {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let body = body.to_string();
        handle(
            &self.db,
            at,
            Request {
                method,
                path,
                query,
                bearer: Some(token),
                idempotency_key: None,
                body: body.as_bytes(),
            },
        )
    }
    /// Sends a job with these files and submits it.
    fn job(&self, at: u64, id: &str, files: &Value) -> Response {
        let made = self.call(at, "POST", "/v1/jobs", &new(id, files));
        assert_eq!(made.status, 200, "{}", made.body);
        self.call(at, "POST", &format!("/v1/jobs/{id}/submit"), &Value::Null)
    }
    fn next(&self, at: u64, worker: &str, cloud: bool, lease: &str) -> Value {
        let body = json!({ "name": worker, "cloud": cloud, "lease": lease, "seats": seats() });
        let reply = self.call(at, "POST", &format!("/v1/workers/{worker}/next"), &body);
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body
    }
    fn working(&self, at: u64, worker: &str, lease: &str, id: &str) -> Value {
        let body = json!({ "name": worker, "lease": lease, "working": id });
        self.call(at, "POST", &format!("/v1/workers/{worker}/next"), &body)
            .body
    }
    fn status(&self, at: u64, id: &str) -> String {
        let job = self.call(at, "GET", &format!("/v1/jobs/{id}"), &Value::Null);
        job.body["status"].as_str().unwrap_or_default().to_owned()
    }
    fn say(&self, at: u64, id: &str, lease: &str, mark: &str, kind: &str) -> u16 {
        let body = json!({ "lease": lease, "mark": mark, "kind": kind, "body": { "text": "hi" } });
        self.call(at, "POST", &format!("/v1/jobs/{id}/events"), &body)
            .status
    }
}

fn seats() -> Value {
    json!([{ "id": "openai", "name": "OpenAI", "kind": "api", "models": [{ "id": "m", "name": "M" }] }])
}

fn new(id: &str, files: &Value) -> Value {
    let order = json!({ "id": id, "chat": "c1", "text": "do it", "seat": "openai", "model": "m",
        "files": files, "at": 1 });
    json!({ "order": order.to_string(), "mac": signed("a") })
}

fn part(text: &str) -> Value {
    json!({ "body": STANDARD.encode(text) })
}

fn another_account_sees_and_changes_nothing<B: Backend>(hub: &Hub<B>) {
    let bob = hub
        .db
        .issue_token(&"bob".into(), 0, 1_000_000)
        .expect("issued");
    hub.job(1, "j1", &json!([]));
    hub.next(1, "pc", false, LEASE);
    for (method, path, body) in [
        ("GET", "/v1/jobs/j1", Value::Null),
        ("POST", "/v1/jobs/j1/cancel", Value::Null),
        ("POST", "/v1/jobs/j1/submit", Value::Null),
        ("GET", "/v1/jobs/j1/parts/in/0/0", Value::Null),
        ("DELETE", "/v1/workers/pc", Value::Null),
    ] {
        assert_eq!(
            hub.call_as(&bob, 2, method, path, &body).status,
            404,
            "{path}"
        );
    }
    let end = json!({ "lease": LEASE, "status": "done" });
    let done = hub.call_as(&bob, 2, "POST", "/v1/jobs/j1/finish", &end);
    assert_eq!(done.status, 404);
    let listed = hub.call_as(&bob, 2, "GET", "/v1/jobs", &Value::Null).body;
    assert_eq!(listed["jobs"], json!([]));
    assert_eq!(hub.status(2, "j1"), "running");
}

fn a_job_waits_for_all_its_files_and_goes_to_one_worker<B: Backend>(hub: &Hub<B>) {
    let files = json!([{ "name": "a.txt", "size": 3, "sha256": "x" }]);
    assert_eq!(hub.job(1, "j1", &files).status, 409, "nothing has arrived");
    assert_eq!(hub.next(1, "pc", false, LEASE)["job"], Value::Null);
    let at = "/v1/jobs/j1/parts/in/0/0";
    assert_eq!(hub.call(1, "PUT", at, &part("abc")).status, 200);
    // Sent twice is there once.
    assert_eq!(hub.call(1, "PUT", at, &part("abc")).status, 200);
    let submit = hub.call(1, "POST", "/v1/jobs/j1/submit", &Value::Null);
    assert_eq!(submit.body["status"], "queued");
    assert_eq!(hub.call(1, "PUT", at, &part("abd")).status, 409, "too late");

    let got = hub.next(2, "pc", false, LEASE);
    assert!(
        got["job"]["order"]
            .as_str()
            .is_some_and(|o| o.contains("do it"))
    );
    assert_eq!(hub.next(2, "laptop", false, OTHER)["job"], Value::Null);
    // The answer was lost and it asks again: the same job, not a second.
    assert_eq!(hub.next(3, "pc", false, LEASE)["job"], got["job"]);
    assert_eq!(hub.call(3, "GET", at, &Value::Null).body, part("abc"));
}

fn the_same_job_sent_again_is_one_job_and_a_changed_one_is_refused<B: Backend>(hub: &Hub<B>) {
    hub.job(1, "j1", &json!([]));
    assert_eq!(hub.job(1, "j1", &json!([])).body["status"], "queued");
    let mut changed = new("j1", &json!([]));
    changed["order"] = json!(
        changed["order"]
            .as_str()
            .expect("text")
            .replace("do it", "x")
    );
    assert_eq!(hub.call(1, "POST", "/v1/jobs", &changed).status, 409);
    let listed = hub.call(1, "GET", "/v1/jobs", &Value::Null).body;
    assert_eq!(listed["jobs"].as_array().map(Vec::len), Some(1));
}

fn a_worker_that_went_away_loses_the_job_and_it_is_not_run_again<B: Backend>(hub: &Hub<B>) {
    hub.job(1, "j1", &json!([]));
    hub.next(1, "pc", false, LEASE);
    assert_eq!(hub.working(50_000, "pc", LEASE, "j1")["held"], true);
    assert_eq!(hub.working(50_000, "laptop", OTHER, "j1")["held"], false);
    let late = 50_000 + 60_001;
    assert_eq!(hub.status(late, "j1"), "failed");
    assert_eq!(hub.working(late, "pc", LEASE, "j1")["held"], false);
    assert_eq!(hub.say(late, "j1", LEASE, "t1", "text"), 409);
    let end = json!({ "lease": LEASE, "status": "done" });
    assert_eq!(
        hub.call(late, "POST", "/v1/jobs/j1/finish", &end).status,
        409
    );
    assert_eq!(hub.next(late, "laptop", false, OTHER)["job"], Value::Null);
}

fn the_cloud_takes_only_what_no_computer_that_is_on_could_do<B: Backend>(hub: &Hub<B>) {
    hub.next(1, "pc", false, LEASE);
    hub.job(2, "j1", &json!([]));
    assert_eq!(hub.next(3, "cloud", true, OTHER)["job"], Value::Null);
    // 45 seconds without a word, and the computer counts as off.
    assert!(hub.next(46_002, "cloud", true, OTHER)["job"].is_object());
}

fn a_worker_without_the_model_leaves_the_job_waiting<B: Backend>(hub: &Hub<B>) {
    hub.job(1, "j1", &json!([]));
    let body = json!({ "name": "pc", "lease": LEASE, "seats": [] });
    let reply = hub.call(1, "POST", "/v1/workers/pc/next", &body).body;
    assert_eq!(reply["job"], Value::Null);
    assert_eq!(hub.status(1, "j1"), "queued");
}

fn a_question_is_answered_once_and_only_if_it_was_asked<B: Backend>(hub: &Hub<B>) {
    hub.job(1, "j1", &json!([]));
    hub.next(1, "pc", false, LEASE);
    let answer = |ask: &str, say: &str| {
        let body = json!({ "ask": ask, "say": say, "mac": signed("b") });
        hub.call(2, "POST", "/v1/jobs/j1/answer", &body).status
    };
    assert_eq!(answer("q1", "allow"), 409);
    assert_eq!(hub.say(2, "j1", LEASE, "ask:q1", "ask"), 200);
    assert_eq!(hub.say(2, "j1", LEASE, "ask:q1", "ask"), 200, "tried again");
    assert_eq!(
        hub.say(2, "j1", LEASE, "x", "answer"),
        400,
        "a worker does not answer"
    );
    assert_eq!(answer("q1", "yes"), 400);
    assert_eq!(answer("q1", "allow"), 200);
    assert_eq!(answer("q1", "refuse"), 409);
    let heard = hub.working(3, "pc", LEASE, "j1");
    assert_eq!(heard["answers"].as_array().map(Vec::len), Some(1));
    assert_eq!(heard["answers"][0]["body"]["say"], "allow");
    let seen = hub.call(3, "GET", "/v1/jobs/j1?after=1", &Value::Null).body;
    assert_eq!(seen["events"].as_array().map(Vec::len), Some(1));
}

fn it_is_done_only_when_every_finished_file_arrived_and_what_was_sent_is_deleted<B: Backend>(
    hub: &Hub<B>,
) {
    let files = json!([{ "name": "a.txt", "size": 3, "sha256": "x" }]);
    hub.job(1, "j1", &files);
    hub.call(1, "PUT", "/v1/jobs/j1/parts/in/0/0", &part("abc"));
    hub.call(1, "POST", "/v1/jobs/j1/submit", &Value::Null);
    hub.next(1, "pc", false, LEASE);
    let end = json!({ "lease": LEASE, "status": "done", "parts": 1 });
    let finish = || hub.call(2, "POST", "/v1/jobs/j1/finish", &end).status;
    assert_eq!(finish(), 409);
    let out = "/v1/jobs/j1/parts/out/0/0";
    assert_eq!(
        hub.call(2, "PUT", out, &part("zip")).status,
        409,
        "no lease"
    );
    let mut mine = part("zip");
    mine["lease"] = json!(LEASE);
    assert_eq!(hub.call(2, "PUT", out, &mine).status, 200);
    assert_eq!(
        [finish(), finish()],
        [200, 200],
        "and again if the answer was lost"
    );
    assert_eq!(hub.status(2, "j1"), "done");
    assert_eq!(hub.call(2, "GET", out, &Value::Null).body, part("zip"));
    let sent = hub.call(2, "GET", "/v1/jobs/j1/parts/in/0/0", &Value::Null);
    assert_eq!(sent.status, 404);
    // A week later all of it is gone.
    let week = 8 * 24 * 60 * 60 * 1000;
    let listed = hub.call(week, "GET", "/v1/jobs", &Value::Null).body;
    assert_eq!(listed["jobs"], json!([]));
    assert_eq!(hub.call(week, "GET", out, &Value::Null).status, 404);
}

fn stopping_ends_a_waiting_job_and_tells_the_worker_of_a_running_one<B: Backend>(hub: &Hub<B>) {
    hub.job(1, "j1", &json!([]));
    let stop = |id: &str| hub.call(2, "POST", &format!("/v1/jobs/{id}/cancel"), &Value::Null);
    assert_eq!(stop("j1").body["status"], "cancelled");
    hub.job(2, "j2", &json!([]));
    hub.next(2, "pc", false, LEASE);
    assert_eq!(stop("j2").body["status"], "running");
    assert_eq!(hub.working(3, "pc", LEASE, "j2")["cancel"], true);
}

fn sealed_keys_reach_only_the_key_they_were_sealed_to<B: Backend>(hub: &Hub<B>) {
    let here = |key: &str| {
        let body =
            json!({ "name": "c", "cloud": true, "lease": LEASE, "key": key, "only_here": true });
        hub.call(1, "POST", "/v1/workers/cloud/next", &body).body["parcel_at"].clone()
    };
    here("KEY1");
    let put = |key: &str| {
        let body = json!({ "key": key, "body": STANDARD.encode("sealed") });
        hub.call(5, "PUT", "/v1/workers/cloud/parcel", &body).status
    };
    assert_eq!(put("KEY2"), 409);
    assert_eq!(put("KEY1"), 200);
    assert_eq!(here("KEY1"), 5);
    let got = hub.call(6, "GET", "/v1/workers/cloud/parcel", &Value::Null);
    assert_eq!(got.body["body"], STANDARD.encode("sealed"));
    assert_eq!(here("KEY3"), 0, "a new key empties it");
}

fn too_much_is_refused<B: Backend>(hub: &Hub<B>) {
    let big = json!([{ "name": "a", "size": 21 * 1024 * 1024, "sha256": "x" }]);
    assert_eq!(
        hub.call(1, "POST", "/v1/jobs", &new("j1", &big)).status,
        413
    );
    let mut many = Vec::new();
    many.resize(11, json!({ "name": "a", "size": 1, "sha256": "x" }));
    assert_eq!(
        hub.call(1, "POST", "/v1/jobs", &new("j1", &json!(many)))
            .status,
        413
    );
    assert_eq!(
        hub.call(1, "POST", "/v1/jobs", &new("../x", &json!([])))
            .status,
        400
    );
    // The bytes that arrive count, whatever the order said.
    let small = json!([{ "name": "a", "size": 1, "sha256": "x" }]);
    hub.call(1, "POST", "/v1/jobs", &new("j2", &small));
    let two = part(&"x".repeat(2 * 1024 * 1024 + 1));
    assert_eq!(
        hub.call(1, "PUT", "/v1/jobs/j2/parts/in/0/0", &two).status,
        413
    );
}

fn devices_pair_by_the_account_and_a_removed_one_stays_out<B: Backend>(hub: &Hub<B>) {
    let device = |letter: &str| json!({ "name": "Phone\n", "key": letter.repeat(64) });
    let put = |id: &str, body: &Value| {
        hub.call(5, "PUT", &format!("/v1/devices/{id}"), body)
            .status
    };
    assert_eq!(put("phone-1", &device("a")), 200);
    assert_eq!(put("phone-1", &device("a")), 200);
    assert_eq!(
        put("phone-1", &device("b")),
        409,
        "nobody takes over another's id"
    );
    assert_eq!(put("phone-2", &device("z")), 400);
    let all = json!({ "devices": [{ "id": "phone-1", "name": "Phone", "key": "a".repeat(64), "since": 5 }] });
    assert_eq!(hub.call(5, "GET", "/v1/devices", &Value::Null).body, all);
    // Nobody else sees it, or can take it away.
    let bob = hub.db.issue_token(&"bob".into(), 0, 1000).expect("issued");
    let seen = hub.call_as(&bob, 5, "GET", "/v1/devices", &Value::Null);
    assert_eq!(seen.body, json!({ "devices": [] }));
    assert_eq!(
        hub.call_as(&bob, 5, "DELETE", "/v1/devices/phone-1", &Value::Null)
            .status,
        404
    );
    // The computer is told with a job whose word counts, and not while there is nothing to check.
    assert!(hub.next(5, "pc", false, LEASE).get("devices").is_none());
    hub.job(6, "j1", &json!([]));
    assert_eq!(hub.next(6, "pc", false, LEASE)["devices"], all["devices"]);
    assert_eq!(
        hub.call(7, "DELETE", "/v1/devices/phone-1", &Value::Null)
            .status,
        200
    );
    assert_eq!(
        hub.call(7, "DELETE", "/v1/devices/phone-1", &Value::Null)
            .status,
        404
    );
    assert_eq!(put("phone-1", &device("a")), 410);
    assert_eq!(
        hub.call(7, "GET", "/v1/devices", &Value::Null).body,
        json!({ "devices": [] })
    );
}

fn a_conversation_on_a_computer_goes_on_only_there<B: Backend>(hub: &Hub<B>) {
    let mut job = new("j1", &json!([]));
    let mut order: Value =
        serde_json::from_str(job["order"].as_str().expect("text")).expect("json");
    order["thread"] = json!("t1");
    order["worker"] = json!("pc");
    // It may be on a model the computer does not list any more.
    order["model"] = json!("not listed");
    job["order"] = json!(order.to_string());
    assert_eq!(hub.call(1, "POST", "/v1/jobs", &job).status, 200);
    hub.call(1, "POST", "/v1/jobs/j1/submit", &Value::Null);
    assert!(hub.next(2, "laptop", false, OTHER)["job"].is_null());
    // Not even one that says it is that computer, when it is a cloud machine.
    assert!(hub.next(2, "pc", true, OTHER)["job"].is_null());
    assert!(hub.next(3, "pc", false, LEASE)["job"].is_object());
}

/// Every test above: one by one on SQLite, and all of them on any other store (`postgres_tests` has one).
macro_rules! on_every_store {
    ($($name:ident,)*) => {
        mod on_sqlite {
            use super::{Database, Hub};
            $(#[test]
            fn $name() {
                super::$name(&Hub::new(Database::in_memory().expect("opens")));
            })*
        }
        #[cfg(feature = "postgres")]
        pub fn all<B: Backend>(fresh: impl Fn() -> B) {
            $($name(&Hub::new(fresh()));)*
        }
    };
}
on_every_store! {
    another_account_sees_and_changes_nothing,
    a_job_waits_for_all_its_files_and_goes_to_one_worker,
    the_same_job_sent_again_is_one_job_and_a_changed_one_is_refused,
    a_worker_that_went_away_loses_the_job_and_it_is_not_run_again,
    the_cloud_takes_only_what_no_computer_that_is_on_could_do,
    a_worker_without_the_model_leaves_the_job_waiting,
    a_question_is_answered_once_and_only_if_it_was_asked,
    it_is_done_only_when_every_finished_file_arrived_and_what_was_sent_is_deleted,
    stopping_ends_a_waiting_job_and_tells_the_worker_of_a_running_one,
    sealed_keys_reach_only_the_key_they_were_sealed_to,
    too_much_is_refused,
    devices_pair_by_the_account_and_a_removed_one_stays_out,
    a_conversation_on_a_computer_goes_on_only_there,
}
