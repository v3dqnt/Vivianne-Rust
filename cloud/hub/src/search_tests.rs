use std::sync::Arc;

use serde_json::{Value, json};

use crate::answer::{Incoming, answer};
use crate::api::Response;
use crate::outside::fake::{Asked, start};
use crate::search::Search;
use crate::signin::SignIns;
use crate::sqlite::Database;

const NOW: u64 = 1_000_000;

fn tavily(asked: &Asked) -> (u16, Value) {
    match asked.body["query"].as_str().unwrap_or_default() {
        "spent" => (432, json!({ "detail": { "error": "plan k_secret" } })),
        "locked" => (401, json!({ "detail": { "error": "k_secret" } })),
        _ => (
            200,
            json!({ "results": [
                { "title": "A", "url": "https://a.example", "content": "x".repeat(9_000) },
                { "title": "B", "url": "javascript:1", "content": "no" },
            ] }),
        ),
    }
}

async fn call(db: &Arc<Database>, sign_ins: &SignIns, signed_in: bool, body: Value) -> Response {
    let token = db.issue_token(&"ada".into(), NOW, 1_000).expect("issued");
    let asked = Incoming {
        method: "POST".to_owned(),
        path: "/v1/search".to_owned(),
        authorization: signed_in.then(|| format!("Bearer {token}")),
        content_type: Some("application/json".to_owned()),
        body: body.to_string().into_bytes(),
        ..Incoming::default()
    };
    answer(db.clone(), sign_ins, NOW, asked).await
}

#[tokio::test]
async fn it_searches_for_who_is_signed_in_and_keeps_the_key() {
    let (address, heard) = start(tavily).await;
    let db = Arc::new(Database::in_memory().expect("opens"));
    let search = Search::new(Some(&address), " k_secret ").expect("a key");
    let on = SignIns::new(None).with_search(search);
    let want = json!({ "want": "gold price", "news": true });
    let found = call(&db, &on, true, want).await;
    assert_eq!(found.status, 200);
    let results = found.body["results"].as_array().expect("results");
    assert_eq!(results.len(), 1, "only pages of the web");
    assert_eq!(results[0]["text"].as_str().map(str::len), Some(1_500));
    {
        let heard = heard.lock().expect("heard");
        assert!(heard[0].head.contains("authorization: bearer k_secret"));
        assert_eq!(heard[0].body["topic"], "news");
        assert_eq!(heard[0].body["search_depth"], "fast");
    }
    for (want, status) in [("spent", 429), ("locked", 503)] {
        let said = call(&db, &on, true, json!({ "want": want })).await;
        assert_eq!(said.status, status);
        assert!(!said.body.to_string().contains("k_secret"));
    }
    let before = heard.lock().expect("heard").len();
    let bad = [
        json!({ "want": " " }),
        json!({ "want": "x".repeat(401) }),
        json!({ "want": "x", "key": 1 }),
    ];
    for body in bad {
        assert_eq!(call(&db, &on, true, body).await.status, 400);
    }
    let one = json!({ "want": "x" });
    assert_eq!(call(&db, &on, false, one.clone()).await.status, 401);
    let off = SignIns::new(None);
    assert_eq!(call(&db, &off, true, one).await.status, 503);
    let after = heard.lock().expect("heard").len();
    assert_eq!(after, before, "none of these went out");
}

#[tokio::test]
async fn a_day_has_an_end() {
    let (address, heard) = start(tavily).await;
    let db = Arc::new(Database::in_memory().expect("opens"));
    let search = Search::new(Some(&address), "k").expect("a key");
    let on = SignIns::new(None).with_search(search);
    let one = json!({ "want": "x" });
    for _ in 0..200 {
        assert_eq!(call(&db, &on, true, one.clone()).await.status, 200);
    }
    assert_eq!(call(&db, &on, true, one).await.status, 429);
    assert_eq!(heard.lock().expect("heard").len(), 200);
}
