//! A person's projects from their own computer, on their profile: synced private, shown one by one, found by handle.

use serde_json::{Value, json};

use crate::api::{Request, Response, handle};
use crate::sqlite::Database;

struct Hub {
    db: Database,
}

impl Hub {
    fn new() -> Self {
        Self {
            db: Database::in_memory().expect("opens"),
        }
    }
    fn token(&self, user: &str) -> String {
        self.db
            .issue_token(&user.into(), 0, 1_000_000)
            .expect("issued")
    }
    fn call(
        &self,
        token: Option<&str>,
        method: &str,
        path: &str,
        query: &str,
        body: &Value,
    ) -> Response {
        let body = body.to_string();
        handle(
            &self.db,
            1000,
            Request {
                method,
                path,
                query,
                bearer: token,
                idempotency_key: None,
                body: body.as_bytes(),
            },
        )
    }
    fn send(&self, token: &str, method: &str, path: &str, body: &Value) -> Response {
        self.call(Some(token), method, path, "", body)
    }
    fn public(&self, path: &str, query: &str) -> Response {
        self.call(None, "GET", path, query, &Value::Null)
    }
}

fn project(id: &str, name: &str) -> Value {
    json!({ "id": id, "name": name, "description": "", "language": "Rust", "github": null })
}

#[test]
fn synced_projects_are_private_until_shown_and_a_later_sync_keeps_the_switch() {
    let hub = Hub::new();
    let me = hub.token("user_ada");
    assert_eq!(
        hub.send(&me, "PUT", "/v1/me/handle", &json!({ "handle": "ada" }))
            .status,
        200
    );
    let synced = hub.send(
        &me,
        "PUT",
        "/v1/me/projects",
        &json!({ "projects": [project("p1", "engine"), project("p2", "client-work")] }),
    );
    assert_eq!(synced.status, 200, "{:?}", synced.body);

    let mine = hub.send(&me, "GET", "/v1/me/projects", &Value::Null);
    assert_eq!(mine.body["projects"].as_array().map(Vec::len), Some(2));
    let page = hub.public("/v1/people/ada", "");
    assert_eq!(page.status, 200);
    assert_eq!(
        page.body["projects"],
        json!([]),
        "nothing is shown until switched on"
    );

    assert_eq!(
        hub.send(
            &me,
            "PUT",
            "/v1/me/projects/p1/shown",
            &json!({ "shown": true })
        )
        .status,
        200
    );
    let described = hub.send(
        &me,
        "PUT",
        "/v1/me/projects/p1/description",
        &json!({ "description": "A small engine." }),
    );
    assert_eq!(described.status, 200, "{:?}", described.body);
    // The same computer syncs again with a new name: the switch stays on.
    hub.send(
        &me,
        "PUT",
        "/v1/me/projects",
        &json!({ "projects": [project("p1", "engine 2")] }),
    );
    let page = hub.public("/v1/people/ada", "");
    assert_eq!(page.body["projects"].as_array().map(Vec::len), Some(1));
    assert_eq!(page.body["projects"][0]["name"], "engine 2");
    assert_eq!(
        page.body["projects"][0]["description"], "A small engine.",
        "a sync never wipes what the person wrote"
    );
    assert_eq!(page.body["handle"], "ada");
    assert!(
        !page.body.to_string().contains("user_ada"),
        "the sign-in id never leaves: {}",
        page.body
    );
    // A sync from another computer that does not have p2 does not take it away.
    assert_eq!(
        hub.send(&me, "GET", "/v1/me/projects", &Value::Null).body["projects"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );

    assert_eq!(
        hub.send(&me, "DELETE", "/v1/me/projects/p1", &Value::Null)
            .status,
        200
    );
    assert_eq!(hub.public("/v1/people/ada", "").body["projects"], json!([]));
}

#[test]
fn people_are_found_by_handle_or_name_unless_they_hide() {
    let hub = Hub::new();
    let ada = hub.token("user_ada");
    let bob = hub.token("user_bob");
    hub.send(&ada, "PUT", "/v1/me", &json!({ "name": "Ada Lovelace" }));
    hub.send(&ada, "PUT", "/v1/me/handle", &json!({ "handle": "ada" }));
    hub.send(&bob, "PUT", "/v1/me/handle", &json!({ "handle": "bobby" }));

    let found = hub.public("/v1/people", "q=love");
    assert_eq!(found.status, 200);
    assert_eq!(found.body["people"][0]["handle"], "ada");
    assert_eq!(found.body["people"][0]["name"], "Ada Lovelace");
    assert_eq!(
        hub.public("/v1/people", "q=bob").body["people"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        hub.public("/v1/people", "q=%25").body["people"],
        json!([]),
        "a wildcard is a letter, not everyone"
    );

    hub.send(
        &bob,
        "PUT",
        "/v1/me/handle",
        &json!({ "handle": "bobby", "hiddenFromSearch": true }),
    );
    assert_eq!(hub.public("/v1/people", "q=bob").body["people"], json!([]));
    assert_eq!(
        hub.public("/v1/people/bobby", "").status,
        200,
        "a hidden person's page still opens by its address"
    );
    assert_eq!(hub.public("/v1/people/nobody", "").status, 404);
}

#[test]
fn handles_are_plain_unique_and_not_the_sites_own_words() {
    let hub = Hub::new();
    let ada = hub.token("user_ada");
    let eve = hub.token("user_eve");
    assert_eq!(
        hub.send(&ada, "PUT", "/v1/me/handle", &json!({ "handle": "Ada" }))
            .status,
        200
    );
    assert_eq!(
        hub.send(&ada, "GET", "/v1/me/projects", &Value::Null).body["handle"],
        "ada"
    );
    assert_eq!(
        hub.send(&eve, "PUT", "/v1/me/handle", &json!({ "handle": "ADA" }))
            .status,
        409
    );
    for bad in [
        "ab",
        "sign-in",
        "admin",
        "a b c",
        "-ada",
        "ada_lovelace",
        &"a".repeat(31),
    ] {
        assert_eq!(
            hub.send(&eve, "PUT", "/v1/me/handle", &json!({ "handle": bad }))
                .status,
            400,
            "{bad}"
        );
    }
}

#[test]
fn what_a_sync_may_say_is_checked() {
    let hub = Hub::new();
    let me = hub.token("user_ada");
    let send = |p: Value| {
        hub.send(&me, "PUT", "/v1/me/projects", &json!({ "projects": [p] }))
            .status
    };
    assert_eq!(
        send(json!({ "id": "p1", "name": "x", "github": "https://github.com/ada/engine" })),
        200
    );
    assert_eq!(
        send(json!({ "id": "p1", "name": "x", "github": "https://token@github.com/ada/engine" })),
        400
    );
    assert_eq!(
        send(json!({ "id": "p1", "name": "x", "github": "https://evil.example/ada" })),
        400
    );
    assert_eq!(send(json!({ "id": "../p", "name": "x" })), 400);
    assert_eq!(send(json!({ "id": "p1", "name": "" })), 400);
    assert_eq!(send(json!({ "id": "p1", "name": "x".repeat(81) })), 400);
    let many: Vec<Value> = (0..201).map(|i| project(&format!("p{i}"), "x")).collect();
    assert_eq!(
        hub.send(&me, "PUT", "/v1/me/projects", &json!({ "projects": many }))
            .status,
        400
    );
}
