//! Friends over the calls: asking by handle, accepting, asking back, and taking it away; answers name only handles.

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
    fn person(&self, user: &str, name: &str) -> String {
        let token = self
            .db
            .issue_token(&user.into(), 0, 1_000_000)
            .expect("issued");
        assert_eq!(
            self.send(&token, "PUT", "/v1/me/handle", &json!({ "handle": name }))
                .status,
            200
        );
        token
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
    fn list(&self, token: &str) -> Value {
        self.send(token, "GET", "/v1/friends", &Value::Null).body
    }
}

fn handles(list: &Value, part: &str) -> Vec<String> {
    list[part]
        .as_array()
        .expect("a list")
        .iter()
        .map(|p| p["handle"].as_str().expect("a handle").to_owned())
        .collect()
}

#[test]
fn a_request_waits_until_accepted_and_then_both_see_each_other() {
    let hub = Hub::new();
    let ada = hub.person("user_ada", "ada");
    let bob = hub.person("user_bob", "bobby");
    let sent = hub.send(&ada, "POST", "/v1/friends", &json!({ "handle": "@bobby" }));
    assert_eq!(sent.status, 200);
    assert_eq!(handles(&sent.body, "i_asked"), ["bobby"]);
    assert_eq!(handles(&hub.list(&bob), "asked_me"), ["ada"]);
    assert!(
        !hub.list(&bob).to_string().contains("user_ada"),
        "no sign-in id in an answer"
    );
    assert_eq!(
        hub.send(&bob, "POST", "/v1/friends/ada/accept", &Value::Null)
            .status,
        200
    );
    assert_eq!(handles(&hub.list(&ada), "friends"), ["bobby"]);
    assert_eq!(handles(&hub.list(&bob), "friends"), ["ada"]);
    assert!(handles(&hub.list(&bob), "asked_me").is_empty());
}

#[test]
fn asking_someone_who_asked_you_makes_you_friends_and_either_can_take_it_away() {
    let hub = Hub::new();
    let ada = hub.person("user_ada", "ada");
    let bob = hub.person("user_bob", "bobby");
    hub.send(&ada, "POST", "/v1/friends", &json!({ "handle": "bobby" }));
    let back = hub.send(&bob, "POST", "/v1/friends", &json!({ "handle": "ada" }));
    assert_eq!(handles(&back.body, "friends"), ["ada"]);
    assert_eq!(
        hub.send(&ada, "DELETE", "/v1/friends/bobby", &Value::Null)
            .status,
        200
    );
    assert!(handles(&hub.list(&bob), "friends").is_empty());
    assert_eq!(
        hub.send(&ada, "DELETE", "/v1/friends/bobby", &Value::Null)
            .status,
        404
    );
}

#[test]
fn no_one_is_asked_who_is_not_there_yourself_included_and_you_need_a_handle_to_ask() {
    let hub = Hub::new();
    let ada = hub.person("user_ada", "ada");
    assert_eq!(
        hub.send(&ada, "POST", "/v1/friends", &json!({ "handle": "nobody" }))
            .status,
        404
    );
    assert_eq!(
        hub.send(&ada, "POST", "/v1/friends", &json!({ "handle": "ada" }))
            .status,
        400
    );
    assert_eq!(
        hub.send(&ada, "POST", "/v1/friends/nobody/accept", &Value::Null)
            .status,
        404
    );
    let bare = hub
        .db
        .issue_token(&"user_cy".into(), 0, 1_000_000)
        .expect("issued");
    assert_eq!(
        hub.send(&bare, "POST", "/v1/friends", &json!({ "handle": "ada" }))
            .status,
        409
    );
    // Accepting a request that was never made is refused, and the other side cannot accept its own request.
    let bob = hub.person("user_bob", "bobby");
    hub.send(&ada, "POST", "/v1/friends", &json!({ "handle": "bobby" }));
    assert_eq!(
        hub.send(&ada, "POST", "/v1/friends/bobby/accept", &Value::Null)
            .status,
        404
    );
    assert_eq!(handles(&hub.list(&bob), "asked_me"), ["ada"]);
}
