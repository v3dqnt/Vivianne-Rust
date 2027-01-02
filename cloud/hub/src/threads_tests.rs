//! Synced conversations over the calls: one account never reaches another's, a stale write is refused, and a
//! deleted conversation stays deleted.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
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
    fn send(&self, token: &str, method: &str, path: &str, body: &Value) -> Response {
        let body = body.to_string();
        handle(
            &self.db,
            1000,
            Request {
                method,
                path,
                query: "",
                bearer: Some(token),
                idempotency_key: None,
                body: body.as_bytes(),
            },
        )
    }
    fn put(&self, token: &str, base: u64, text: &str) -> Response {
        let body = json!({ "base_rev": base, "title": "t", "body": STANDARD.encode(text) });
        self.send(token, "PUT", "/v1/threads/abc", &body)
    }
    fn get(&self, token: &str) -> Response {
        self.send(token, "GET", "/v1/threads/abc", &Value::Null)
    }
}

#[test]
fn another_account_cannot_read_list_change_or_delete_it() {
    let hub = Hub::new();
    let (ada, bob) = (hub.token("user_ada"), hub.token("user_bob"));
    assert_eq!(hub.put(&ada, 0, "secret \u{0}").status, 200);
    assert_eq!(hub.get(&bob).status, 404);
    let listed = hub.send(&bob, "GET", "/v1/threads", &Value::Null);
    assert_eq!(listed.body["threads"], json!([]));
    assert_eq!(
        hub.send(&bob, "DELETE", "/v1/threads/abc", &Value::Null)
            .status,
        404
    );
    // The same id is a conversation of his own, not hers.
    assert_eq!(hub.put(&bob, 0, "mine").status, 200);
    assert_eq!(hub.get(&ada).body["body"], STANDARD.encode("secret \u{0}"));
}

#[test]
fn a_stale_write_is_refused_and_a_repeat_of_the_same_one_is_not() {
    let hub = Hub::new();
    let ada = hub.token("user_ada");
    assert_eq!(hub.put(&ada, 0, "one").body["rev"], 1);
    assert_eq!(hub.put(&ada, 0, "one").body["rev"], 1);
    assert_eq!(hub.put(&ada, 1, "two").body["rev"], 2);
    assert_eq!(hub.put(&ada, 1, "other").status, 409);
    assert_eq!(hub.get(&ada).body["body"], STANDARD.encode("two"));
}

#[test]
fn a_deleted_one_is_emptied_and_cannot_be_put_back() {
    let hub = Hub::new();
    let ada = hub.token("user_ada");
    hub.put(&ada, 0, "one");
    assert_eq!(
        hub.send(&ada, "DELETE", "/v1/threads/abc", &Value::Null)
            .status,
        200
    );
    assert_eq!(hub.get(&ada).body["body"], "");
    assert_eq!(hub.put(&ada, 2, "again").status, 410);
}

#[test]
fn ids_that_could_leave_a_folder_and_bodies_past_the_cap_are_refused() {
    let hub = Hub::new();
    let ada = hub.token("user_ada");
    let body = json!({ "base_rev": 0, "title": "t", "body": "eA==" });
    assert_eq!(hub.send(&ada, "PUT", "/v1/threads/a.b", &body).status, 400);
    let long = "x".repeat(crate::threads::MOST_BYTES + 1);
    assert_eq!(hub.put(&ada, 0, &long).status, 413);
}
