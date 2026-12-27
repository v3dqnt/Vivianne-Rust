//! Held calls: each leg of a job is heard of as it happens, and a call that does not ask is answered as before. The
//! times are printed (`--nocapture`).

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use crate::answer::{Incoming, answer};
use crate::api::{Response, handle};
use crate::signin::SignIns;
use crate::sqlite::Database;

const LEASE: &str = "0123456789abcdef0123456789abcdef";
const NOW: u64 = 1000;

#[derive(Clone)]
struct Rig {
    db: Arc<Database>,
    sign_ins: Arc<SignIns>,
    token: String,
}

fn incoming(rig: &Rig, method: &str, path: &str, body: &Value) -> Incoming {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    Incoming {
        method: method.to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        authorization: Some(format!("Bearer {}", rig.token)),
        content_type: Some("application/json".to_owned()),
        body: if body.is_null() {
            Vec::new()
        } else {
            body.to_string().into_bytes()
        },
        ..Incoming::default()
    }
}

impl Rig {
    fn new() -> Self {
        let db = Database::in_memory().expect("opens");
        let token = db
            .issue_token(&"ada".into(), 0, u64::from(u32::MAX))
            .expect("issued");
        Self {
            db: Arc::new(db),
            sign_ins: Arc::new(SignIns::new(None)),
            token,
        }
    }

    /// Through the service, so a change wakes what is held.
    async fn call(&self, method: &str, path: &str, body: Value) -> Response {
        let request = incoming(self, method, path, &body);
        let done = answer(self.db.clone(), &self.sign_ins, NOW, request).await;
        assert_eq!(done.status, 200, "{path}: {}", done.body);
        done
    }

    /// Straight to storage, as through another instance of the service: nothing here is woken.
    fn elsewhere(&self, method: &str, path: &str, body: &Value) {
        let request = incoming(self, method, path, body);
        let done = handle(
            &*self.db,
            NOW,
            crate::api::Request {
                method: &request.method,
                path: &request.path,
                query: &request.query,
                bearer: Some(&self.token),
                idempotency_key: None,
                body: &request.body,
            },
        );
        assert_eq!(done.status, 200, "{path}: {}", done.body);
    }

    async fn create(&self, id: &str) {
        let order = json!({ "id": id, "chat": "c1", "text": "do it", "seat": "openai", "model": "m",
            "files": [], "at": 1 });
        let new =
            json!({ "order": order.to_string(), "mac": format!("phone-1.{}", "a".repeat(128)) });
        self.call("POST", "/v1/jobs", new).await;
    }

    /// Holds `method path`, does `change`, and says how long after it the reply came.
    async fn heard(
        &self,
        leg: &str,
        (method, path, body): (&'static str, String, Value),
        change: impl Future<Output = ()>,
    ) -> (Value, Duration) {
        let rig = self.clone();
        let held = tokio::spawn(async move {
            let done = rig.call(method, &path, body).await;
            (done.body, Instant::now())
        });
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!held.is_finished(), "{leg}: answered with nothing to say");
        let from = Instant::now();
        change.await;
        let (body, at) = held.await.expect("it answered");
        let took = at.saturating_duration_since(from);
        println!("{leg}: {} ms", took.as_millis());
        assert_eq!(body["waited"], true, "{leg}");
        (body, took)
    }
}

fn next(working: Option<&str>) -> (&'static str, String, Value) {
    let seats = json!([{ "id": "openai", "name": "OpenAI", "kind": "api",
        "models": [{ "id": "m", "name": "M" }] }]);
    let mut body = json!({ "name": "pc", "lease": LEASE, "seats": seats });
    if let Some(job) = working {
        body["working"] = json!(job);
    }
    ("POST", "/v1/workers/w1/next?wait=10".to_owned(), body)
}

fn read(after: u64, was: &str) -> (&'static str, String, Value) {
    let path = format!("/v1/jobs/j1?after={after}&wait=10&was={was}");
    ("GET", path, Value::Null)
}

fn event(mark: &str, kind: &str) -> Value {
    json!({ "lease": LEASE, "mark": mark, "kind": kind, "body": { "ask": "q1", "text": "hi" } })
}

/// Well under the second a held call takes to look again, so it was woken.
const AT_ONCE: Duration = Duration::from_millis(500);

#[tokio::test(flavor = "multi_thread")]
async fn every_leg_of_a_job_is_heard_of_as_it_happens() {
    let rig = Rig::new();
    rig.create("j1").await;
    // The computer's first call makes it known.
    rig.call("POST", "/v1/workers/w1/next", next(None).2).await;

    let submit = rig.call("POST", "/v1/jobs/j1/submit", Value::Null);
    let (given, took) = rig
        .heard("send to claim", next(None), async {
            submit.await;
        })
        .await;
    assert!(given["job"].is_object() && took < AT_ONCE);

    let said = rig.call("POST", "/v1/jobs/j1/events", event("ask:q1", "ask"));
    let (heard, took) = rig
        .heard("progress to phone", read(0, "running"), async {
            said.await;
        })
        .await;
    assert!(heard["events"].as_array().is_some_and(|e| e.len() == 1) && took < AT_ONCE);

    let answered = rig.call(
        "POST",
        "/v1/jobs/j1/answer",
        json!({ "ask": "q1", "say": "allow", "mac": format!("phone-1.{}", "b".repeat(128)) }),
    );
    let (got, took) = rig
        .heard("answer to computer", next(Some("j1")), async {
            answered.await;
        })
        .await;
    assert!(got["answers"].as_array().is_some_and(|a| a.len() == 1) && took < AT_ONCE);

    let seen = got["answers"][0]["seq"].as_u64().expect("numbered");
    let (method, path, mut body) = next(Some("j1"));
    body["read"] = json!(seen);
    let stop = rig.call("POST", "/v1/jobs/j1/cancel", Value::Null);
    let (got, took) = rig
        .heard("stop to computer", (method, path, body), async {
            stop.await;
        })
        .await;
    assert!(got["cancel"] == true && took < AT_ONCE);

    let end = json!({ "lease": LEASE, "status": "cancelled", "parts": 0 });
    let finish = rig.call("POST", "/v1/jobs/j1/finish", end);
    let (over, took) = rig
        .heard("end to phone", read(seen, "running"), async {
            finish.await;
        })
        .await;
    assert!(over["status"] == "cancelled" && took < AT_ONCE);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_made_through_another_instance_is_found_by_looking_again() {
    let rig = Rig::new();
    rig.create("j1").await;
    rig.call("POST", "/v1/workers/w1/next", next(None).2).await;
    let (given, took) = rig
        .heard("send to claim, other instance", next(None), async {
            rig.elsewhere("POST", "/v1/jobs/j1/submit", &Value::Null);
        })
        .await;
    assert!(given["job"].is_object() && took < Duration::from_secs(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_that_does_not_ask_is_answered_at_once_and_a_quiet_one_in_the_end() {
    let rig = Rig::new();
    let (method, _, body) = next(None);
    let from = Instant::now();
    let plain = rig.call(method, "/v1/workers/w1/next", body.clone()).await;
    assert!(plain.body.get("waited").is_none() && from.elapsed() < AT_ONCE);
    let quiet = rig.call(method, "/v1/workers/w1/next?wait=1", body).await;
    assert!(quiet.body["waited"] == true && from.elapsed() >= Duration::from_secs(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_computer_that_has_sent_no_models_is_not_held() {
    let rig = Rig::new();
    let (method, path, mut body) = next(None);
    body["seats"] = json!([]);
    let from = Instant::now();
    let done = rig.call(method, &path, body).await;
    assert!(done.body["want_seats"] == true && from.elapsed() < AT_ONCE);
}
