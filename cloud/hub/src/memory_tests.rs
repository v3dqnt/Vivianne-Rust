//! A memory over the calls: one account never reaches another's, two devices lose nothing, a list sent twice is done
//! once, and what is forgotten is gone from the file every device takes.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use vivianne_facts::facts::Memory;

use crate::api::{Request, Response, handle};
use crate::backend::Backend;
use crate::sqlite::Database;

fn token(db: &impl Backend, user: &str) -> String {
    db.issue_token(&user.into(), 0, 1_000_000).expect("issued")
}

fn send(db: &impl Backend, token: &str, method: &str, path: &str, body: &Value) -> Response {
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

fn tell(db: &impl Backend, token: &str, id: &str, deeds: &Value) -> Response {
    let body = json!({ "id": id, "deeds": deeds });
    send(db, token, "POST", "/v1/memory/life", &body)
}

fn lives(name: &str, city: &str) -> Value {
    json!([{ "do": "remember",
        "args": { "text": format!("{name} lives in {city}"), "about": name, "slot": "lives_in", "value": city },
        "heard": { "lines": [format!("{name} lives in {city}")] } }])
}

fn ask(db: &impl Backend, token: &str, query: &str) -> String {
    let deeds = json!([{ "do": "recall", "args": { "query": query } }]);
    let reply = tell(db, token, "asking-1", &deeds);
    assert_eq!(reply.status, 200, "{:?}", reply.body);
    reply.body["replies"][0]["text"]
        .as_str()
        .expect("text")
        .to_owned()
}

/// Run on both stores.
pub(crate) fn all<B: Backend>(fresh: impl Fn() -> B) {
    let db = fresh();
    let (ada, bob) = (token(&db, "user_ada"), token(&db, "user_bob"));
    let first = tell(&db, &ada, "list-0001", &lives("Zubin", "Leeds"));
    assert_eq!((first.status, &first.body["rev"]), (200, &json!(1)));
    // Another account has none of it, and a memory of its own.
    assert!(ask(&db, &bob, "where does Zubin live").contains("Nothing in memory"));
    let listed = send(&db, &bob, "GET", "/v1/memory/life", &Value::Null);
    assert_eq!(listed.body["facts"], json!([]));
    // The same list again changes nothing and says the same.
    let again = tell(&db, &ada, "list-0001", &lives("Zubin", "Leeds"));
    assert_eq!(again.body, first.body);
    // Asking writes nothing.
    assert!(ask(&db, &ada, "where does Zubin live").contains("Leeds"));
    let rev = send(&db, &ada, "GET", "/v1/memory/life/rev", &Value::Null);
    assert_eq!(rev.body["rev"], 1);
    let beside = json!([{ "do": "beside", "request": "where does Zubin live", "begins": true }]);
    let said = tell(&db, &ada, "asking-2", &beside);
    assert_eq!(said.body["rev"], 1);
    assert!(
        said.body["replies"][0]["recalled"]
            .as_str()
            .is_some_and(|t| t.contains("Leeds"))
    );
    // The coding agents' part is apart.
    let code = send(&db, &ada, "GET", "/v1/memory/code", &Value::Null);
    assert_eq!(code.body["fact_count"], 0);
    // Forgotten here, it is not in the file a device takes, nor in the reply kept for a second try.
    let gone = json!([{ "do": "unsay", "text": "Zubin lives in Leeds" }]);
    assert_eq!(
        tell(&db, &ada, "list-0002", &gone).body["replies"][0]["forgotten"],
        1
    );
    let file = send(&db, &ada, "GET", "/v1/memory/life/file", &Value::Null);
    let bytes = STANDARD
        .decode(file.body["body"].as_str().expect("body"))
        .expect("base64");
    let held = Memory::from_bytes(&bytes).expect("a memory");
    assert_eq!(held.count().expect("count"), 0);
    assert!(
        held.done("list-0001")
            .expect("read")
            .is_none_or(|kept| !kept.contains("Leeds"))
    );
}

#[test]
fn a_memory_is_one_persons_and_changes_once() {
    all(|| Database::in_memory().expect("opens"));
}

#[test]
fn devices_writing_at_once_lose_nothing() {
    let folder = std::env::temp_dir().join(format!("hub-memory-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    let path = folder.join("hub.db");
    let ada = token(&Database::open(&path).expect("opens"), "user_ada");
    std::thread::scope(|s| {
        for device in 0..3 {
            let (path, ada) = (&path, &ada);
            s.spawn(move || {
                let db = Database::open(path).expect("opens");
                for n in 0..5 {
                    let id = format!("device-{device}-{n}");
                    let deeds = lives(&format!("Person{device}x{n}"), "Pune");
                    // A device tries again when it is told to.
                    while tell(&db, ada, &id, &deeds).status == 409 {}
                }
            });
        }
    });
    let db = Database::open(&path).expect("opens");
    let listed = send(&db, &ada, "GET", "/v1/memory/life", &Value::Null);
    assert_eq!(listed.body["fact_count"], 15);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn nothing_else_gets_in() {
    let db = Database::in_memory().expect("opens");
    let ada = token(&db, "user_ada");
    let none = Value::Null;
    assert_eq!(
        send(&db, "wrong", "GET", "/v1/memory/life", &none).status,
        401
    );
    assert_eq!(
        send(&db, &ada, "GET", "/v1/memory/other", &none).status,
        404
    );
    // A device cannot hand over a file.
    assert_eq!(
        send(&db, &ada, "PUT", "/v1/memory/life/file", &none).status,
        404
    );
    assert_eq!(tell(&db, &ada, "short", &json!([])).status, 400);
    let secret = json!([{ "do": "keep", "new": { "about": "me", "slot": null, "value": "x",
        "text": "My card is 4111 1111 1111 1111", "source": "said", "began": null, "ended": null,
        "learned": null, "evidence": null } }]);
    assert_eq!(tell(&db, &ada, "list-0003", &secret).status, 200);
    let listed = send(&db, &ada, "GET", "/v1/memory/life", &none);
    assert_eq!(listed.body["fact_count"], 0);
}

#[test]
fn erasing_leaves_an_empty_memory_that_devices_notice() {
    let db = Database::in_memory().expect("opens");
    let ada = token(&db, "user_ada");
    tell(&db, &ada, "list-0001", &lives("Zubin", "Leeds"));
    assert_eq!(
        send(&db, &ada, "DELETE", "/v1/memory/life", &Value::Null).status,
        200
    );
    let listed = send(&db, &ada, "GET", "/v1/memory/life", &Value::Null);
    assert_eq!(
        (&listed.body["rev"], &listed.body["fact_count"]),
        (&json!(2), &json!(0))
    );
}

/// `cargo test --release -p vivianne-hub how_long -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn how_long_a_call_takes() {
    for facts in [100, 1_000, 10_000] {
        let db = Database::in_memory().expect("opens");
        let ada = token(&db, "user_ada");
        let all: Vec<Value> = (0..facts)
            .map(|n| lives(&format!("Person{n}"), &format!("City{}", n % 97))[0].clone())
            .collect();
        for (at, some) in all.chunks(200).enumerate() {
            tell(&db, &ada, &format!("filling-{at}"), &json!(some));
        }
        let held = crate::memory::Memories::memory_of(&db, &"user_ada".into(), "life")
            .expect("read")
            .expect("kept");
        let time = |work: &dyn Fn(usize)| {
            let mut took: Vec<_> = (0..15)
                .map(|n| {
                    let start = std::time::Instant::now();
                    work(n);
                    start.elapsed()
                })
                .collect();
            took.sort();
            took[7]
        };
        let read = time(&|_| {
            ask(&db, &ada, "where does Person42 live");
        });
        let write = time(&|n| {
            let id = format!("writing-{n}");
            tell(&db, &ada, &id, &lives(&format!("New{n}"), "Pune"));
        });
        println!(
            "{facts} facts, {} KB: recall {read:?}, remember {write:?}",
            held.body.len() / 1024
        );
    }
}
