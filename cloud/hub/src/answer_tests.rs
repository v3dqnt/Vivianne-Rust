//! The request path every host shares: limits, content type, request ids.

use std::sync::Arc;

use super::*;
use crate::keys::Vault;
use crate::sqlite::Database;

const NOW: u64 = 1_000_000;

fn request(method: &str, path: &str, token: Option<&str>, body: &str) -> Incoming {
    Incoming {
        method: method.to_owned(),
        path: path.to_owned(),
        authorization: token.map(|t| format!("Bearer {t}")),
        content_type: (!body.is_empty()).then(|| "application/json".to_owned()),
        client: Some("203.0.113.9".to_owned()),
        body: body.as_bytes().to_vec(),
        ..Incoming::default()
    }
}

#[test]
fn the_websites_sign_in_is_off_unless_set_up_and_needs_a_token() {
    let rig = Rig::new();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    let asked = |token: Option<&str>| {
        runtime
            .block_on(answer(
                rig.db.clone(),
                &rig.sign_ins,
                NOW,
                request("POST", "/v1/sign-in/session", token, ""),
            ))
            .status
    };
    assert_eq!(asked(Some("a.b.c")), 404);
    assert_eq!(asked(None), 404);
}

struct Rig {
    db: Arc<Database>,
    sign_ins: SignIns,
}

impl Rig {
    fn new() -> Self {
        Self {
            db: Arc::new(Database::in_memory().expect("opens")),
            sign_ins: SignIns::new(None),
        }
    }

    fn token(&self, user: &str) -> String {
        self.db
            .issue_token(&user.into(), NOW, 60 * 60 * 1000)
            .expect("issued")
    }

    async fn ask(&self, request: Incoming) -> Response {
        answer(Arc::clone(&self.db), &self.sign_ins, NOW, request).await
    }
}

#[tokio::test]
async fn the_health_call_needs_no_sign_in_and_says_nothing_else() {
    let done = Rig::new().ask(request("GET", "/v1/health", None, "")).await;
    assert_eq!((done.status, done.body), (200, json!({ "ok": true })));
}

#[tokio::test]
async fn a_body_must_be_json_and_a_browser_preflight_is_refused() {
    let rig = Rig::new();
    let token = rig.token("ann");
    let mut text = request("POST", "/v1/projects", Some(&token), "{}");
    text.content_type = Some("text/plain".to_owned());
    assert_eq!(rig.ask(text).await.status, 415);
    let mut none = request("POST", "/v1/projects", Some(&token), "{}");
    none.content_type = None;
    assert_eq!(rig.ask(none).await.status, 415);
    let mut charset = request("POST", "/v1/projects", Some(&token), "{}");
    charset.content_type = Some("Application/JSON; charset=utf-8".to_owned());
    assert_eq!(
        rig.ask(charset).await.status,
        400,
        "JSON is read; this body is not a project"
    );
    assert_eq!(
        rig.ask(request("OPTIONS", "/v1/me", None, "")).await.status,
        405
    );
}

#[tokio::test]
async fn a_body_with_a_field_the_call_does_not_take_is_refused_not_merged() {
    let rig = Rig::new();
    let token = rig.token("ann");
    let body = r#"{"slug":"a-project","name":"A","owner":"mallory","role":"owner"}"#;
    let done = rig
        .ask(request("POST", "/v1/projects", Some(&token), body))
        .await;
    assert_eq!(done.status, 400, "{:?}", done.body);
    let mine = rig.ask(request("GET", "/v1/mine", Some(&token), "")).await;
    assert_eq!(mine.body["projects"], json!([]), "nothing was made");
}

#[tokio::test]
async fn a_failure_carries_an_id_to_quote_and_a_success_does_not() {
    let rig = Rig::new();
    let refused = rig.ask(request("GET", "/v1/me", None, "")).await;
    assert_eq!(refused.status, 401);
    assert_eq!(refused.body["request_id"].as_str().map(str::len), Some(12));
    let token = rig.token("ann");
    let fine = rig.ask(request("GET", "/v1/me", Some(&token), "")).await;
    assert_eq!(fine.status, 200);
    assert!(fine.body.get("request_id").is_none());
}

#[tokio::test]
async fn signing_in_is_slowed_for_an_address_that_keeps_asking() {
    let rig = Rig::new();
    for _ in 0..SIGN_INS_PER_ADDRESS {
        let done = rig.ask(request("GET", "/v1/sign-in", None, "")).await;
        assert_eq!(
            done.status, 404,
            "no provider is set up here, which is all this test needs"
        );
    }
    let slowed = rig.ask(request("GET", "/v1/sign-in", None, "")).await;
    assert_eq!(slowed.status, 429);
    assert!(slowed.body["retry_after"].as_u64().is_some_and(|s| s >= 1));
    let mut other = request("GET", "/v1/sign-in", None, "");
    other.client = Some("198.51.100.4".to_owned());
    assert_eq!(
        rig.ask(other).await.status,
        404,
        "another address is not affected"
    );
}

#[tokio::test]
async fn an_address_that_keeps_sending_unknown_tokens_is_slowed_even_with_a_good_one() {
    let rig = Rig::new();
    let good = rig.token("ann");
    for i in 0..FAILURES_PER_ADDRESS {
        let done = rig
            .ask(request(
                "GET",
                "/v1/me",
                Some(&format!("vivs_guess{i}")),
                "",
            ))
            .await;
        assert_eq!(done.status, 401);
    }
    let slowed = rig.ask(request("GET", "/v1/me", Some(&good), "")).await;
    assert_eq!(slowed.status, 429);
    let mut elsewhere = request("GET", "/v1/me", Some(&good), "");
    elsewhere.client = Some("198.51.100.4".to_owned());
    assert_eq!(rig.ask(elsewhere).await.status, 200);
    let public = rig.ask(request("GET", "/v1/directory", None, "")).await;
    assert_eq!(
        public.status, 200,
        "the public directory does not send credentials"
    );
}

#[tokio::test]
async fn making_things_is_metered_for_each_session() {
    let rig = Rig::new();
    let token = rig.token("ann");
    let other = rig.token("bea");
    for i in 0..MAKING_PER_SESSION {
        let body = format!(r#"{{"slug":"project-{i:02}","name":"P{i}"}}"#);
        let done = rig
            .ask(request("POST", "/v1/projects", Some(&token), &body))
            .await;
        assert_eq!(done.status, 200, "{i}: {:?}", done.body);
    }
    let over = rig
        .ask(request(
            "POST",
            "/v1/projects",
            Some(&token),
            r#"{"slug":"one-more","name":"X"}"#,
        ))
        .await;
    assert_eq!(over.status, 429, "{:?}", over.body);
    let reading = rig.ask(request("GET", "/v1/mine", Some(&token), "")).await;
    assert_eq!(reading.status, 200, "reading is not metered like making");
    let theirs = rig
        .ask(request(
            "POST",
            "/v1/projects",
            Some(&other),
            r#"{"slug":"bea-one","name":"B"}"#,
        ))
        .await;
    assert_eq!(theirs.status, 200, "another session has its own allowance");
}

#[tokio::test]
async fn changing_your_own_page_is_metered_tighter_than_reading_it() {
    let rig = Rig::new();
    let token = rig.token("ann");
    for i in 0..PROFILE_WRITES_PER_SESSION {
        let body = format!(r#"{{"bio":"v{i}"}}"#);
        let done = rig.ask(request("PUT", "/v1/me", Some(&token), &body)).await;
        assert_eq!(done.status, 200, "{i}: {:?}", done.body);
    }
    let over = rig
        .ask(request(
            "PUT",
            "/v1/me",
            Some(&token),
            r#"{"bio":"one more"}"#,
        ))
        .await;
    assert_eq!(over.status, 429, "{:?}", over.body);
    let reading = rig.ask(request("GET", "/v1/me", Some(&token), "")).await;
    assert_eq!(reading.status, 200, "reading is not metered like writing");
}

#[test]
fn a_log_line_names_the_route_without_who_or_what() {
    assert_eq!(
        route_label("/v1/friends/bobby/accept"),
        "/v1/friends/:user/accept"
    );
    assert_eq!(
        route_label("/v1/projects/6ebb006ab/members/alice/role"),
        "/v1/projects/:id/members/:user/role"
    );
    assert_eq!(
        route_label("/v1/join-requests/abc/decide"),
        "/v1/join-requests/abc/decide"
    );
    assert_eq!(route_label("/v1/me"), "/v1/me");
    assert_ne!(short("203.0.113.9"), "203.0.113.9");
    assert_eq!(short("203.0.113.9").len(), 12);
}

#[test]
fn a_very_long_query_is_refused_before_anything_reads_it() {
    let rig = Rig::new();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    let mut long = request("GET", "/v1/directory", None, "");
    long.query = format!("q={}", "a".repeat(MAX_QUERY));
    let refused = runtime.block_on(answer(rig.db.clone(), &rig.sign_ins, NOW, long));
    assert_eq!(refused.status, 414);
    let mut short = request("GET", "/v1/directory", None, "");
    short.query = "q=rust".to_owned();
    let allowed = runtime.block_on(answer(rig.db.clone(), &rig.sign_ins, NOW, short));
    assert_eq!(allowed.status, 200);
}

#[test]
fn a_provider_key_follows_the_person_and_nobody_else() {
    let mut rig = Rig::new();
    let (ada, bob) = (rig.token("ada"), rig.token("bob"));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    let call = |rig: &Rig, token: &str, method: &str, query: &str, body: &str| {
        let asked = Incoming {
            query: query.to_owned(),
            ..request(method, "/v1/keys/sarvam", Some(token), body)
        };
        runtime.block_on(answer(rig.db.clone(), &rig.sign_ins, NOW, asked))
    };
    let sent = r#"{"key":"sk_test_1234"}"#;
    // Never kept unsealed.
    assert_eq!(call(&rig, &ada, "PUT", "", sent).status, 503);
    rig.sign_ins = SignIns::new(None).with_vault(Vault::new(&"s".repeat(40)).expect("a vault"));
    assert_eq!(call(&rig, "vivs_x", "GET", "", "").status, 401);
    assert_eq!(call(&rig, &ada, "GET", "", "").body, json!({ "rev": 0 }));
    assert_eq!(
        call(&rig, &ada, "PUT", "", r#"{"key":"has a space"}"#).status,
        400
    );
    assert_eq!(call(&rig, &ada, "PUT", "", sent).body, json!({ "rev": 1 }));
    assert_eq!(
        call(&rig, &ada, "GET", "", "").body,
        json!({ "rev": 1, "key": "sk_test_1234" })
    );
    assert_eq!(
        call(&rig, &ada, "GET", "have=1", "").body,
        json!({ "rev": 1 })
    );
    assert_eq!(call(&rig, &bob, "GET", "", "").body, json!({ "rev": 0 }));
    // Taken away on one device, the others hear of it.
    assert_eq!(call(&rig, &ada, "DELETE", "", "").body, json!({ "rev": 2 }));
    assert_eq!(
        call(&rig, &ada, "GET", "have=1", "").body,
        json!({ "rev": 2, "key": null })
    );
}
#[test]
fn debugging_requests_omits_request_values() {
    let incoming = Incoming {
        authorization: Some("Bearer sample-token".into()),
        query: "some-query".into(),
        body: b"private body".to_vec(),
        ..Incoming::default()
    };
    let request = crate::api::Request {
        bearer: Some("sample-token"),
        query: &incoming.query,
        body: &incoming.body,
        ..crate::api::Request::default()
    };
    assert_eq!(format!("{incoming:?}"), "Incoming { body_bytes: 12, .. }");
    assert_eq!(format!("{request:?}"), "Request { body_bytes: 12, .. }");
}
