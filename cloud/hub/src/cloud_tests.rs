use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use crate::answer::{Incoming, answer};
use crate::api::Response;
use crate::cloud::Cloud;
use crate::jobs::{Cell, Cells as _, cells};
use crate::keys::Vault;
use crate::outside::fake::{Heard, start};
use crate::signin::SignIns;
use crate::sqlite::Database;

const MINUTE: u64 = 60_000;
const LEASE: &str = "0123456789abcdef0123456789abcdef";

struct Rig {
    db: Arc<Database>,
    sign_ins: SignIns,
    heard: Heard,
    now: AtomicU64,
}

impl Rig {
    /// Boat, whose machine is ready the second time it is asked.
    async fn new(minutes: &str) -> Self {
        let looks = AtomicU64::new(0);
        let (address, heard) = start(move |asked| {
            let state = match (asked.method.as_str(), asked.path.as_str()) {
                ("GET", _) if looks.fetch_add(1, Ordering::SeqCst) % 2 == 1 => "idle",
                _ => "provisioning",
            };
            (
                200,
                json!({ "ok": true, "sandbox": { "id": "bx_1", "state": state } }),
            )
        })
        .await;
        let cloud = Cloud::new(
            Some(&format!("{address}/api/v1/")),
            "boat_x",
            "viv",
            Some(minutes),
        );
        let vault = Vault::new(&"s".repeat(40)).expect("a vault");
        Self {
            db: Arc::new(Database::in_memory().expect("opens")),
            sign_ins: SignIns::new(None)
                .with_vault(vault)
                .with_cloud(cloud.expect("set up")),
            heard,
            now: AtomicU64::new(1_000 * MINUTE),
        }
    }

    fn later(&self, ms: u64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }

    async fn call(&self, token: &str, method: &str, path: &str, body: Value) -> Response {
        let asked = Incoming {
            method: method.to_owned(),
            path: path.to_owned(),
            authorization: Some(format!("Bearer {token}")),
            content_type: Some("application/json".to_owned()),
            body: body.to_string().into_bytes(),
            ..Incoming::default()
        };
        let now = self.now.load(Ordering::SeqCst);
        answer(self.db.clone(), &self.sign_ins, now, asked).await
    }

    async fn person(&self, name: &str) -> String {
        let token = self.db.issue_token(&name.into(), 0, u64::from(u32::MAX));
        let token = token.expect("issued");
        let key = json!({ "key": format!("sk_{name}_12345") });
        assert_eq!(
            self.call(&token, "PUT", "/v1/keys/sarvam", key)
                .await
                .status,
            200
        );
        token
    }

    async fn job(&self, token: &str, id: &str, more: Value) {
        let mut order = json!({ "id": id, "chat": "c", "text": "do it", "seat": "sarvam", "model": "m",
            "files": [], "at": 1 });
        for (k, v) in more.as_object().into_iter().flatten() {
            order[k] = v.clone();
        }
        let new =
            json!({ "order": order.to_string(), "mac": format!("phone-1.{}", "a".repeat(128)) });
        assert_eq!(self.call(token, "POST", "/v1/jobs", new).await.status, 200);
        let path = format!("/v1/jobs/{id}/submit");
        assert_eq!(
            self.call(token, "POST", &path, Value::Null).await.status,
            200
        );
    }

    async fn wake(&self, token: &str) -> Value {
        self.call(token, "POST", "/v1/cloud/wake", Value::Null)
            .await
            .body
    }

    /// Wakes until the machine was told to work. What it was told on its standard input.
    async fn up(&self, token: &str) -> Value {
        for _ in 0..4 {
            assert_eq!(self.wake(token).await["state"], "starting");
        }
        let heard = self.heard.lock().expect("heard");
        let told = heard
            .iter()
            .rev()
            .find(|a| a.path.ends_with("/commands"))
            .expect("told");
        assert!(!told.body["command"].to_string().contains("sk_"));
        serde_json::from_str(told.body["stdin"].as_str().expect("text")).expect("json")
    }

    fn asked(&self, method: &str) -> usize {
        self.heard
            .lock()
            .expect("heard")
            .iter()
            .filter(|a| a.method == method)
            .count()
    }

    fn used(&self, who: &str) -> u64 {
        let sql = "SELECT used FROM hub_use WHERE member = $1 AND what = 'cloud'";
        match &self.db.read(sql, cells![who]).expect("read")[..] {
            [row] => match row[0] {
                Cell::Int(n) => u64::try_from(n).expect("not below nothing"),
                _ => panic!("a number"),
            },
            _ => 0,
        }
    }
}

fn next(seat: &str) -> Value {
    let seats =
        json!([{ "id": seat, "name": "S", "kind": "api", "models": [{ "id": "m", "name": "M" }] }]);
    // It says it is no cloud machine; that does not count.
    json!({ "name": "pc", "cloud": false, "lease": LEASE, "seats": seats })
}

#[tokio::test]
async fn it_is_rented_once_for_a_job_only_it_can_do_and_given_back() {
    let rig = Rig::new("60/90").await;
    let stranger = rig.db.issue_token(&"eve".into(), 0, u64::from(u32::MAX));
    let ready = async |t: &str| rig.call(t, "GET", "/v1/cloud", Value::Null).await.body;
    assert_eq!(ready(&stranger.expect("issued")).await["ready"], false);
    let ada = rig.person("ada").await;
    assert_eq!(ready(&ada).await["ready"], true);
    // Nothing to do, so nothing is rented. A conversation on a computer is for that computer.
    assert_eq!(rig.wake(&ada).await["state"], "off");
    rig.job(&ada, "t", json!({ "thread": "x", "worker": "pc" }))
        .await;
    assert_eq!(rig.wake(&ada).await["state"], "off");
    rig.job(&ada, "j1", Value::Null).await;
    assert_eq!(
        rig.call(
            &ada,
            "POST",
            "/v1/workers/pc/next",
            json!({ "name": "pc", "lease": LEASE,
        "only_here": true, "seats": next("sarvam")["seats"] })
        )
        .await
        .status,
        200
    );
    assert_eq!(rig.wake(&ada).await["state"], "off", "her computer is on");
    assert_eq!(rig.asked("POST"), 0);

    rig.later(2 * MINUTE);
    let told = rig.up(&ada).await;
    assert_eq!(told["keys"], json!({ "sarvam": "sk_ada_12345" }));
    let (token, worker) = (
        told["token"].as_str().unwrap(),
        told["worker"].as_str().unwrap(),
    );
    {
        let heard = rig.heard.lock().unwrap();
        let made = &heard[0];
        assert_eq!(made.path, "/api/v1/sandboxes");
        assert!(made.head.contains("authorization: bearer boat_x"));
        assert!(made.head.contains(&format!("idempotency-key: {worker}")));
        assert_eq!(
            (&made.body["noEnv"], &made.body["ttlSeconds"]),
            (&json!(true), &json!(1800))
        );
        assert!(!made.body.to_string().contains("sk_ada"));
    }
    assert_eq!(
        (rig.asked("POST"), rig.used("ada"), rig.used("")),
        (2, 30, 30)
    );

    // It takes the job, and the phone hears that it is on.
    let path = format!("/v1/workers/{worker}/next");
    let took = rig.call(token, "POST", &path, next("sarvam")).await;
    assert!(took.body["job"]["order"].as_str().unwrap().contains("j1"));
    assert_eq!(rig.wake(&ada).await["state"], "on");
    let listed = rig.call(&ada, "GET", "/v1/workers", Value::Null).await;
    let me = listed.body["workers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["id"] == worker)
        .unwrap();
    assert_eq!(me["cloud"], true);

    // Still at it when its time is nearly over: it gets more, once.
    let working = json!({ "name": "x", "lease": LEASE, "working": "j1" });
    for _ in 0..21 {
        rig.later(MINUTE - 1);
        assert_eq!(
            rig.call(token, "POST", &path, working.clone()).await.body["held"],
            true
        );
    }
    assert_eq!((rig.asked("PATCH"), rig.used("ada")), (1, 45));
    let end = json!({ "lease": LEASE, "status": "done" });
    assert_eq!(
        rig.call(token, "POST", "/v1/jobs/j1/finish", end)
            .await
            .status,
        200
    );

    // Asleep: its token is nothing any more, and what it did not use comes back.
    assert_eq!(
        rig.call(token, "POST", "/v1/cloud/sleep", Value::Null)
            .await
            .status,
        200
    );
    assert_eq!(
        rig.call(token, "POST", &path, next("sarvam")).await.status,
        401
    );
    assert_eq!((rig.asked("DELETE"), rig.used("ada")), (1, 45 - 24));
    assert_eq!(rig.used(""), rig.used("ada"));
}

#[tokio::test]
async fn its_token_opens_nothing_but_the_jobs_it_took() {
    let rig = Rig::new("60/600").await;
    let ada = rig.person("ada").await;
    rig.job(&ada, "mine", Value::Null).await;
    let told = rig.up(&ada).await;
    let (token, worker) = (
        told["token"].as_str().unwrap(),
        told["worker"].as_str().unwrap(),
    );
    // Another provider's models are not for it, whatever it says it has.
    let path = format!("/v1/workers/{worker}/next");
    rig.job(&ada, "openai", json!({ "seat": "openai" })).await;
    let none = rig.call(token, "POST", &path, next("openai")).await;
    assert_eq!((none.status, &none.body["job"]), (200, &Value::Null));
    for (method, path) in [
        ("GET", "/v1/me"),
        ("GET", "/v1/jobs"),
        ("GET", "/v1/jobs/mine"),
        ("GET", "/v1/devices"),
        ("PUT", "/v1/devices/evil"),
        ("GET", "/v1/keys/sarvam"),
        ("GET", "/v1/threads"),
        ("GET", "/v1/memory/life"),
        ("GET", "/v1/apps"),
        ("GET", "/v1/workers"),
        ("POST", "/v1/jobs"),
        ("POST", "/v1/cloud/wake"),
        ("POST", "/v1/workers/pc/next"),
        ("POST", "/v1/jobs/mine/events"),
        ("POST", "/v1/jobs/mine/answer"),
        ("GET", "/v1/jobs/mine/parts/in/0/0"),
    ] {
        let status = rig.call(token, method, path, Value::Null).await.status;
        assert_eq!(status, 403, "{method} {path}");
    }
    assert_eq!(
        rig.call("vivw_guess", "GET", "/v1/jobs", Value::Null)
            .await
            .status,
        401
    );
}

#[tokio::test]
async fn a_day_has_an_end_and_two_calls_at_once_rent_one() {
    let rig = Rig::new("60/50").await;
    let (ada, bob) = (rig.person("ada").await, rig.person("bob").await);
    rig.job(&ada, "a", Value::Null).await;
    rig.job(&bob, "b", Value::Null).await;
    let (one, two) = tokio::join!(rig.wake(&ada), rig.wake(&ada));
    assert_eq!(
        (&one["state"], &two["state"]),
        (&json!("starting"), &json!("starting"))
    );
    assert_eq!((rig.asked("POST"), rig.used("ada")), (1, 30));
    // Everybody's minutes are not enough for Bob, and it is not counted against him.
    let no = rig.call(&bob, "POST", "/v1/cloud/wake", Value::Null).await;
    assert_eq!((no.status, rig.used("bob")), (429, 0));
    // One that never calls is given up, and its minutes come back.
    rig.up(&ada).await;
    rig.later(6 * MINUTE);
    let off = rig.wake(&ada).await;
    assert_eq!(
        (&off["state"], off["why"].as_str().unwrap().is_empty()),
        (&json!("off"), false)
    );
    assert_eq!((rig.asked("DELETE"), rig.used("ada")), (1, 6));
}
