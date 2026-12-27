//! Old and new phones, service and computers together: nobody is given a part of an order it would not understand, and
//! what the person said about where is kept to.

use serde_json::{Value, json};

use crate::api::{Request, Response, handle};
use crate::sqlite::Database;

const PC: &str = "0123456789abcdef0123456789abcdef";
const CLOUD: &str = "ffffffffffffffffffffffffffffffff";

struct Hub(Database, String);

impl Hub {
    fn new() -> Self {
        let db = Database::in_memory().expect("opens");
        let token = db
            .issue_token(&"ada".into(), 0, u64::from(u32::MAX))
            .expect("issued");
        Self(db, token)
    }

    fn call(&self, method: &str, path: &str, body: &Value) -> Response {
        let body = body.to_string();
        handle(
            &self.0,
            1,
            Request {
                method,
                path,
                query: "",
                bearer: Some(&self.1),
                idempotency_key: None,
                body: body.as_bytes(),
            },
        )
    }

    /// A worker's call. `new`: one that says what it knows.
    fn seen(&self, id: &str, cloud: bool, new: bool, more: &Value) -> Value {
        let mut body = json!({ "name": id, "cloud": cloud, "lease": if cloud { CLOUD } else { PC },
            "seats": [{ "id": "sarvam", "name": "Sarvam", "kind": "api", "models": [{ "id": "m", "name": "M", "modes": ["ask", "plan"] }] }] });
        if new {
            body["supports"] = json!([
                "project",
                "thinking",
                "switch_model",
                "title",
                "mode",
                "kind",
                "find"
            ]);
        }
        for (k, v) in more.as_object().into_iter().flatten() {
            body[k] = v.clone();
        }
        let reply = self.call("POST", &format!("/v1/workers/{id}/next"), &body);
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body
    }

    /// Sends a job whose order has these parts besides the usual ones.
    fn send(&self, id: &str, more: &Value) -> Response {
        let mut order = json!({ "id": id, "chat": "c1", "text": "do it", "seat": "sarvam", "model": "m",
            "files": [], "at": 1 });
        for (k, v) in more.as_object().into_iter().flatten() {
            order[k] = v.clone();
        }
        let mac = format!("phone-1.{}", "a".repeat(128));
        let made = self.call(
            "POST",
            "/v1/jobs",
            &json!({ "order": order.to_string(), "mac": mac }),
        );
        if made.status == 200 {
            self.call("POST", &format!("/v1/jobs/{id}/submit"), &Value::Null);
        }
        made
    }
}

fn given(reply: &Value) -> bool {
    !reply["job"].is_null()
}

#[test]
fn a_part_of_an_order_goes_only_to_a_worker_that_knows_it() {
    // What the order says, and whether an old and a new computer may take it.
    for (more, old, new) in [
        (json!({}), true, true),
        (json!({ "title": "Fix it" }), true, true),
        (json!({ "place": "pc" }), true, true),
        (json!({ "thinking": "high" }), false, true),
        (
            json!({ "switch_model": true, "thread": "t1", "worker": "pc" }),
            false,
            true,
        ),
        (json!({ "project": "p1", "worker": "pc" }), false, true),
        (json!({ "mode": "plan" }), false, true),
        (json!({ "kind": "superbot" }), false, true),
        (
            json!({ "find": true, "worker": "pc", "kind": "code" }),
            false,
            true,
        ),
        // A mode the model cannot be held to goes to nobody.
        (json!({ "mode": "auto" }), false, false),
    ] {
        for (is_new, takes) in [(false, old), (true, new)] {
            let hub = Hub::new();
            assert_eq!(hub.send("j1", &more).status, 200, "{more}");
            assert_eq!(
                given(&hub.seen("pc", false, is_new, &json!({}))),
                takes,
                "{more} new={is_new}"
            );
        }
    }
}

#[test]
fn a_computer_known_to_be_old_is_refused_in_words_and_one_put_back_is_trusted_no_more() {
    let hub = Hub::new();
    hub.seen("pc", false, false, &json!({}));
    let refused = hub.send("j1", &json!({ "project": "p1", "worker": "pc" }));
    assert_eq!(refused.status, 409);
    assert!(
        refused.body.to_string().contains("Update Vivianne on pc"),
        "{}",
        refused.body
    );

    hub.seen(
        "pc",
        false,
        true,
        &json!({ "projects": [{ "id": "p1", "name": "Shop" }] }),
    );
    assert_eq!(
        hub.send("j2", &json!({ "thinking": "low", "worker": "pc" }))
            .status,
        200
    );
    // The older version again: the job made for the newer one waits.
    assert!(!given(&hub.seen("pc", false, false, &json!({}))));
    let list = hub.call("GET", "/v1/workers", &Value::Null).body;
    assert_eq!(list["workers"][0]["supports"], json!([]));
    assert_eq!(list["workers"][0]["projects"], json!([]));
}

#[test]
fn projects_are_listed_and_asked_for_again_when_they_are_missing() {
    let hub = Hub::new();
    let first = hub.seen("pc", false, false, &json!({}));
    assert_eq!(
        first["takes"],
        json!([
            "project",
            "thinking",
            "switch_model",
            "title",
            "place",
            "mode",
            "kind",
            "find"
        ])
    );
    // It says what it knows but its projects were never sent: they are wanted.
    assert_eq!(hub.seen("pc", false, true, &json!({}))["want_seats"], true);
    let sent = json!({ "projects": [{ "id": "p1", "name": "Shop" }] });
    let told = hub.seen("pc", false, true, &sent);
    assert_ne!(told["want_seats"], true);
    hub.seen("pc", false, true, &json!({ "seats": null }));
    let list = hub.call("GET", "/v1/workers", &Value::Null).body;
    assert_eq!(list["takes"][4], "place");
    assert_eq!(
        list["workers"][0]["projects"],
        json!([{ "id": "p1", "name": "Shop" }])
    );
    assert_eq!(list["workers"][0]["seats"][0]["id"], "sarvam");
}

#[test]
fn where_the_person_said_is_where_it_is_done() {
    // The place asked for, and whether the computer that is on and the cloud may take it.
    for (more, pc, cloud) in [
        (json!({}), true, false),
        (json!({ "place": "pc" }), true, false),
        (json!({ "place": "cloud" }), false, true),
    ] {
        let hub = Hub::new();
        hub.seen("pc", false, true, &json!({ "only_here": true }));
        assert_eq!(hub.send("j1", &more).status, 200);
        assert_eq!(
            given(&hub.seen("box", true, true, &json!({}))),
            cloud,
            "{more}"
        );
        assert_eq!(
            given(&hub.seen("pc", false, true, &json!({}))),
            pc,
            "{more}"
        );
    }
}

#[test]
fn the_cloud_is_never_given_what_it_could_only_get_wrong() {
    let hub = Hub::new();
    for more in [
        json!({ "place": "cloud", "project": "p1", "worker": "pc" }),
        json!({ "place": "cloud", "thread": "t1" }),
        json!({ "place": "cloud", "seat": "openai" }),
    ] {
        assert_eq!(hub.send("j1", &more).status, 409, "{more}");
    }
    assert_eq!(hub.send("j1", &json!({ "project": "p1" })).status, 400);
    assert_eq!(hub.send("j1", &json!({ "thinking": "most" })).status, 400);
    assert_eq!(hub.send("j1", &json!({ "place": "moon" })).status, 400);
}

#[test]
fn a_mode_and_a_sort_of_work_are_refused_in_words_where_they_cannot_be_kept() {
    let hub = Hub::new();
    hub.seen("pc", false, false, &json!({}));
    for more in [json!({ "mode": "plan" }), json!({ "kind": "code" })] {
        let mut more = more;
        more["worker"] = json!("pc");
        let refused = hub.send("j1", &more);
        assert_eq!(refused.status, 409, "{more}");
        assert!(refused.body.to_string().contains("Update Vivianne on pc"));
    }
    hub.seen("pc", false, true, &json!({ "projects": [] }));
    let refused = hub.send("j1", &json!({ "mode": "auto", "worker": "pc" }));
    assert!(
        refused.body.to_string().contains("cannot be held"),
        "{}",
        refused.body
    );
    for more in [
        json!({ "kind": "superbot", "project": "p1", "worker": "pc" }),
        json!({ "kind": "superbot", "thread": "t1", "worker": "pc" }),
        json!({ "mode": "yolo" }),
        json!({ "kind": "other" }),
        json!({ "find": true }),
        json!({ "find": true, "worker": "pc", "project": "p1" }),
        json!({ "find": true, "worker": "pc", "kind": "superbot" }),
    ] {
        assert_eq!(hub.send("j1", &more).status, 400, "{more}");
    }
}

#[test]
fn what_the_phone_signs_is_taken_and_given_to_the_right_one() {
    // The fields `botClient.give` writes, one for each way the phone hands work over (`client/bot.test.ts` there).
    let code = json!({ "kind": "code", "worker": "pc", "mode": "ask", "title": "Login" });
    for (more, cloud) in [
        (json!({ "find": true }), false),
        (json!({ "switch_model": true, "thread": "t1" }), false),
        (json!({ "project": "p1" }), false),
        (
            json!({ "project": "p1", "switch_model": true, "thread": "t1" }),
            false,
        ),
        (json!({ "kind": "superbot", "worker": "pc" }), false),
        (json!({ "place": "cloud" }), true),
    ] {
        let mut order = if more.get("kind").is_some() || cloud {
            json!({})
        } else {
            code.clone()
        };
        for (k, v) in more.as_object().into_iter().flatten() {
            order[k] = v.clone();
        }
        let hub = Hub::new();
        // Exactly what a computer of this version says it takes.
        let takes = json!({ "supports": vivianne_projects::jobs::WORKER_TAKES, "projects": [] });
        hub.seen("pc", false, false, &takes);
        let made = hub.send("j1", &order);
        assert_eq!(made.status, 200, "{order} {}", made.body);
        // A cloud image from before any of this takes what is sent to the cloud.
        assert_eq!(
            given(&hub.seen("box", true, false, &json!({}))),
            cloud,
            "{order}"
        );
        assert_eq!(
            given(&hub.seen("pc", false, false, &takes)),
            !cloud,
            "{order}"
        );
    }
}
