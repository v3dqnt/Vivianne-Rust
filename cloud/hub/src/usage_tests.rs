//! Reported usage over the calls: a repeat replaces, devices add up, and accounts stay apart.

use serde_json::{Value, json};

use crate::api::{Request, Response, handle};
use crate::sqlite::Database;
use crate::usage::MOST_KEPT;

fn send(db: &Database, token: &str, method: &str, path: &str, body: &Value) -> Response {
    let body = body.to_string();
    handle(
        db,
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

fn report(day: &str, input: u64) -> Value {
    json!({ "rows": [{ "day": day, "model": "sarvam/sarvam-105b", "requests": 1, "input": input, "output": 2,
        "cache_read": 0, "cache_write": 0, "cost_micros": 5, "cost_partial": false }] })
}

#[test]
fn a_repeat_replaces_devices_add_up_and_accounts_stay_apart() {
    let db = Database::in_memory().expect("opens");
    let token = |user: &str| db.issue_token(&user.into(), 0, 1_000_000).expect("issued");
    let (ada, bob) = (token("user_ada"), token("user_bob"));
    let day = "2026-12-23";
    for (device, input) in [("pc", 10), ("pc", 30), ("cloud", 100)] {
        let path = format!("/v1/usage/{device}");
        assert_eq!(
            send(&db, &ada, "PUT", &path, &report(day, input)).status,
            200
        );
    }
    let seen = send(&db, &ada, "GET", "/v1/usage", &Value::Null).body;
    assert_eq!(seen["rows"][0]["input"], 130);
    assert_eq!(seen["rows"][0]["requests"], 2);
    let other = send(&db, &bob, "GET", "/v1/usage", &Value::Null).body;
    assert_eq!(other["rows"], json!([]));
    assert_eq!(
        send(&db, &ada, "PUT", "/v1/usage/pc", &report("today", 1)).status,
        400
    );
}

#[test]
fn a_full_account_can_replace_usage_but_an_over_limit_report_is_atomic() {
    let db = Database::in_memory().expect("opens");
    db.connection()
        .execute(
            "WITH RECURSIVE numbers(n) AS (
                 SELECT 1 UNION ALL SELECT n + 1 FROM numbers WHERE n < ?1
             ) INSERT INTO usage
             SELECT 'user_ada', 'pc', '2026-12-23', 'model-' || n, 1, 10, 0, 0, 0, 0, 0
             FROM numbers",
            [MOST_KEPT],
        )
        .expect("at capacity");
    let token = db
        .issue_token(&"user_ada".into(), 0, 1_000_000)
        .expect("issued");
    let report_with = |models: &[&str], input| {
        json!({ "rows": models.iter().map(|model| {
            let mut row = report("2026-12-23", input)["rows"][0].clone();
            row["model"] = json!(model);
            row
        }).collect::<Vec<_>>() })
    };
    let put = |body: &Value| send(&db, &token, "PUT", "/v1/usage/pc", body).status;
    assert_eq!(put(&report_with(&["model-1", "model-1"], 20)), 200);
    assert_eq!(put(&report_with(&["model-1", "new-model"], 30)), 413);
    let input: u64 = db
        .connection()
        .query_row(
            "SELECT input FROM usage WHERE model = 'model-1'",
            [],
            |row| row.get(0),
        )
        .expect("replacement survives rejected batch");
    assert_eq!(input, 20);
}
