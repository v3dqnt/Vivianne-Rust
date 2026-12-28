use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::answer::{Incoming, answer};
use crate::api::Response;
use crate::backend::Backend;
use crate::cloud::Cloud;
use crate::jobs::{Cell, cells};
use crate::keys::Vault;
use crate::outside::fake::{Heard, start};
use crate::sandbox::Account;
use crate::signin::SignIns;
use crate::sqlite::Database;

const MINUTE: u64 = 60_000;
const LEASE: &str = "0123456789abcdef0123456789abcdef";

struct Rig<B> {
    db: Arc<B>,
    sign_ins: SignIns,
    heard: Heard,
    now: AtomicU64,
}

/// A store may wait for its answer, which a thread that runs futures must be told.
fn stored<T>(ask: impl FnOnce() -> T) -> T {
    tokio::task::block_in_place(ask)
}

impl<B: Backend + 'static> Rig<B> {
    /// Vercel, whose machine runs the second time it is looked at.
    async fn new(db: Arc<B>, minutes: &str) -> Self {
        let looks = AtomicU64::new(0);
        let (address, heard) = start(move |asked| {
            let path = asked.path.split('?').next().unwrap_or_default();
            let reply = if path.ends_with("/stdin") || path.ends_with("/cmd") {
                json!({ "command": { "id": "cmd_1" }, "bytesWritten": 1 })
            } else {
                let again = asked.method == "GET" && looks.fetch_add(1, Ordering::SeqCst) % 2 == 1;
                let status = if again { "running" } else { "pending" };
                json!({ "sandbox": { "currentSessionId": "sbx_1" }, "session": { "id": "sbx_1", "status": status } })
            };
            (200, reply)
        })
        .await;
        let account = Account {
            token: "vercel_x",
            team: "team_1",
            project: "prj_1",
            snapshot: "snap_1",
        };
        let cloud = Cloud::new(Some(&format!("{address}/")), &account, Some(minutes));
        let vault = Vault::new(&"s".repeat(40)).expect("a vault");
        Self {
            db,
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

    fn token(&self, name: &str) -> String {
        stored(|| self.db.issue_token(&name.into(), 0, u64::from(u32::MAX))).expect("issued")
    }

    async fn person(&self, name: &str) -> String {
        let token = self.token(name);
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
        for asked in heard.iter().filter(|a| !a.path.contains("/stdin")) {
            let all = asked.body.to_string();
            assert!(!all.contains("sk_") && !all.contains("vivw_"), "{all}");
        }
        let told = heard
            .iter()
            .rev()
            .find(|a| a.path.contains("/cmd_1/stdin?"))
            .expect("told");
        assert_eq!(
            (&told.body["offset"], &told.body["close"]),
            (&json!(0), &json!(true))
        );
        let data = told.body["data"].as_str().expect("text");
        serde_json::from_slice(&STANDARD.decode(data).expect("base64")).expect("json")
    }

    /// How often `method` was asked of a path holding `part`.
    fn asked(&self, method: &str, part: &str) -> usize {
        self.heard
            .lock()
            .expect("heard")
            .iter()
            .filter(|a| a.method == method && a.path.contains(part))
            .count()
    }

    fn used(&self, who: &str) -> u64 {
        let sql = "SELECT used FROM hub_use WHERE member = $1 AND what = 'cloud'";
        match &stored(|| self.db.read(sql, cells![who])).expect("read")[..] {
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

async fn it_is_rented_once_for_a_job_only_it_can_do_and_given_back<B: Backend + 'static>(
    db: Arc<B>,
) {
    let rig = Rig::new(db, "60/90").await;
    let stranger = rig.token("eve");
    let ready = async |t: &str| rig.call(t, "GET", "/v1/cloud", Value::Null).await.body;
    assert_eq!(ready(&stranger).await["ready"], false);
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
    assert_eq!(rig.asked("POST", ""), 0);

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
        assert_eq!(made.path, "/v3/sandboxes?teamId=team_1");
        assert!(made.head.contains("authorization: bearer vercel_x"));
        assert_eq!(
            made.body,
            json!({ "projectId": "prj_1", "name": worker, "timeout": 1_800_000, "persistent": false,
                "source": { "type": "snapshot", "snapshotId": "snap_1" }, "tags": { "app": "vivianne" } })
        );
        let ran = heard
            .iter()
            .find(|a| a.path.contains("/sbx_1/cmd?"))
            .unwrap();
        assert_eq!(ran.body["attachStdin"], true);
        assert_eq!(ran.body.get("env"), None);
    }
    assert_eq!(
        (rig.asked("POST", ""), rig.used("ada"), rig.used("")),
        (3, 30, 30)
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
    assert_eq!(
        (rig.asked("POST", "/extend-timeout"), rig.used("ada")),
        (1, 45)
    );
    // Vercel ends a session at 45 minutes, so no more is asked for or counted.
    for _ in 0..10 {
        rig.later(MINUTE - 1);
        rig.call(token, "POST", &path, working.clone()).await;
    }
    assert_eq!(
        (rig.asked("POST", "/extend-timeout"), rig.used("ada")),
        (1, 45)
    );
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
    assert_eq!(
        (
            rig.asked("DELETE", "?teamId=team_1&projectId=prj_1"),
            rig.used("ada")
        ),
        (1, 45 - 14)
    );
    assert_eq!(rig.used(""), rig.used("ada"));
}

async fn its_token_opens_nothing_but_the_jobs_it_took<B: Backend + 'static>(db: Arc<B>) {
    let rig = Rig::new(db, "60/600").await;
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
    let mut both = next("openai");
    let sarvam = next("sarvam")["seats"][0].clone();
    both["seats"].as_array_mut().unwrap().push(sarvam);
    both["seats"][1]["models"][0]["id"] = json!("another");
    let none = rig.call(token, "POST", &path, both).await;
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

async fn a_day_has_an_end_and_two_calls_at_once_rent_one<B: Backend + 'static>(db: Arc<B>) {
    let rig = Rig::new(db, "60/50").await;
    let (ada, bob) = (rig.person("ada").await, rig.person("bob").await);
    rig.job(&ada, "a", Value::Null).await;
    rig.job(&bob, "b", Value::Null).await;
    let (one, two) = tokio::join!(rig.wake(&ada), rig.wake(&ada));
    assert_eq!(
        (&one["state"], &two["state"]),
        (&json!("starting"), &json!("starting"))
    );
    assert_eq!((rig.asked("POST", ""), rig.used("ada")), (1, 30));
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
    assert_eq!((rig.asked("DELETE", ""), rig.used("ada")), (1, 6));

    // Another is not rented at once for the same work, and is after a while, or once the key is another.
    let made = rig.asked("POST", "");
    assert_eq!(rig.wake(&ada).await["why"], off["why"]);
    assert_eq!(rig.asked("POST", ""), made);
    rig.later(11 * MINUTE);
    let told = rig.up(&ada).await;
    let path = format!("/v1/workers/{}/next", told["worker"].as_str().unwrap());
    let token = told["token"].as_str().unwrap();
    // Its key opens nothing: it ends now, and says so.
    let bad = json!({ "name": "x", "lease": LEASE, "seats": [] });
    rig.call(token, "POST", &path, bad.clone()).await;
    assert_eq!(rig.call(token, "POST", &path, bad).await.status, 401);
    assert_eq!(rig.asked("DELETE", ""), 2);
    let why = rig.wake(&ada).await["why"].to_string();
    assert!(why.contains("your key"), "{why}");
    let other = json!({ "key": "sk_ada_another" });
    rig.call(&ada, "PUT", "/v1/keys/sarvam", other).await;
    assert_eq!(rig.wake(&ada).await["state"], "starting");
}

async fn a_lost_answer_neither_makes_two_nor_starts_blind<B: Backend + 'static>(db: Arc<B>) {
    let mut rig = Rig::new(db, "60/600").await;
    let made = AtomicU64::new(0);
    let (address, heard) = start(move |asked| {
        let path = asked.path.split('?').next().unwrap_or_default();
        match (asked.method.as_str(), path) {
            // The first answer is lost on the way; asked again, the name is taken.
            ("POST", "/v3/sandboxes") if made.fetch_add(1, Ordering::SeqCst) == 0 => {
                (502, Value::Null)
            }
            ("POST", "/v3/sandboxes") => (409, json!({ "error": { "message": "taken" } })),
            ("POST", p) if p.ends_with("/cmd") => (502, Value::Null),
            _ => (
                200,
                json!({ "sandbox": { "currentSessionId": "sbx_1" }, "session": { "status": "running" } }),
            ),
        }
    })
    .await;
    let account = Account {
        token: "t",
        team: "team_1",
        project: "prj_1",
        snapshot: "snap_1",
    };
    let cloud = Cloud::new(Some(&format!("{address}/")), &account, None).expect("set up");
    rig.sign_ins = SignIns::new(None)
        .with_vault(Vault::new(&"s".repeat(40)).expect("a vault"))
        .with_cloud(cloud);
    rig.heard = heard;
    let ada = rig.person("ada").await;
    rig.job(&ada, "a", Value::Null).await;
    assert_eq!(rig.wake(&ada).await["state"], "starting");
    assert_eq!(rig.wake(&ada).await["state"], "starting");
    assert_eq!(rig.asked("GET", "/v2/sandboxes/cloud-"), 1, "found by name");
    // Without the command's id it cannot be told anything.
    let off = rig.wake(&ada).await;
    assert_eq!(off["state"], "off");
    assert_eq!((rig.asked("DELETE", ""), rig.used("ada")), (1, 0));
}

/// Each on a store of its own.
pub fn all<B: Backend + 'static>(fresh: impl Fn() -> B) {
    let run = tokio::runtime::Runtime::new().expect("a runtime");
    // Held here to its end: a store with threads of its own cannot be let go of by a future.
    let db = Arc::new(fresh());
    run.block_on(it_is_rented_once_for_a_job_only_it_can_do_and_given_back(
        Arc::clone(&db),
    ));
    let db = Arc::new(fresh());
    run.block_on(its_token_opens_nothing_but_the_jobs_it_took(Arc::clone(
        &db,
    )));
    let db = Arc::new(fresh());
    run.block_on(a_day_has_an_end_and_two_calls_at_once_rent_one(Arc::clone(
        &db,
    )));
    let db = Arc::new(fresh());
    run.block_on(a_lost_answer_neither_makes_two_nor_starts_blind(
        Arc::clone(&db),
    ));
}

#[test]
fn it_holds_on_sqlite() {
    all(|| Database::in_memory().expect("opens"));
}
