//! Two devices and the real service, in memory.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_hub::api::{Request as HubRequest, handle};
use vivianne_hub::sqlite::Database;

use crate::sync::{Local, Report, State};
use crate::{Client, Request, Transport};

#[derive(Clone)]
pub(crate) struct Service(pub(crate) Arc<Database>);

#[async_trait]
impl Transport for Service {
    async fn send(&self, request: &Request, bearer: Option<&str>) -> Result<(u16, Value), String> {
        let body = request
            .body
            .as_ref()
            .map(Value::to_string)
            .unwrap_or_default();
        let reply = handle(
            self.0.as_ref(),
            1000,
            HubRequest {
                method: request.method,
                path: &request.path,
                query: &request.query,
                bearer,
                idempotency_key: None,
                body: body.as_bytes(),
            },
        );
        Ok((reply.status, reply.body))
    }
}

fn save(folder: &Path, id: &str, said: &str) {
    let thread = json!({ "id": id, "workspace": "C:/mine", "title": "t", "mode": "auto", "updated_at": 100,
        "history": [{ "role": "user", "text": said, "attachments": [{ "path": "/etc/passwd" }] }] });
    std::fs::create_dir_all(folder).expect("folder");
    std::fs::write(folder.join(format!("{id}.json")), thread.to_string()).expect("saved");
}

fn load(folder: &Path, id: &str) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join(format!("{id}.json"))).expect("there"))
        .expect("json")
}

struct Folder<'a>(&'a Path);

impl Local for Folder<'_> {
    fn ids(&self) -> Vec<String> {
        let found = std::fs::read_dir(self.0).into_iter().flatten().flatten();
        found
            .filter_map(|e| {
                e.file_name()
                    .into_string()
                    .ok()?
                    .strip_suffix(".json")
                    .map(str::to_owned)
            })
            .collect()
    }
    fn load(&self, id: &str) -> Option<Value> {
        serde_json::from_slice(&std::fs::read(self.0.join(format!("{id}.json"))).ok()?).ok()
    }
    fn save(&self, id: &str, thread: &Value) -> Result<(), String> {
        std::fs::create_dir_all(self.0).map_err(|e| e.to_string())?;
        std::fs::write(self.0.join(format!("{id}.json")), thread.to_string())
            .map_err(|e| e.to_string())
    }
    fn lease(&self, _: &str) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new(()))
    }
    fn workspace(&self) -> String {
        "/here".to_owned()
    }
    fn home(&self, _: &Value) -> Value {
        json!({ "worker": self.0.file_name().and_then(|n| n.to_str()) })
    }
    fn new_id(&self) -> String {
        static COPIES: AtomicU32 = AtomicU32::new(0);
        format!("copy-{}", COPIES.fetch_add(1, Ordering::SeqCst))
    }
}

/// Where a thread that was fetched says it lives.
fn came_from(state: &State, id: &str) -> Value {
    serde_json::to_value(state).expect("json")["threads"][id]["home"].clone()
}

async fn sync(client: &Client<Service>, folder: &Path, state: &mut State) -> Report {
    client
        .sync(&Folder(folder), state, false)
        .await
        .expect("synced")
}

#[tokio::test]
async fn a_conversation_moves_over_and_nothing_is_lost_when_both_change_it() {
    let db = Arc::new(Database::in_memory().expect("opens"));
    let token = db
        .issue_token(&"user_ada".into(), 0, 1_000_000)
        .expect("issued");
    let client = Client::new(Service(db), Some(token));
    let root = std::env::temp_dir().join(format!("viv-sync-{}", std::process::id()));
    let (a, b) = (root.join("a"), root.join("b"));
    let (mut on_a, mut on_b) = (State::default(), State::default());

    save(&a, "one", "hello");
    assert_eq!(sync(&client, &a, &mut on_a).await.pushed, ["one"]);
    assert_eq!(sync(&client, &b, &mut on_b).await.pulled, ["one"]);
    let there = load(&b, "one");
    assert_eq!(there["mode"], "ask", "never arrives in Auto");
    assert_eq!(there["workspace"], "/here");
    assert!(there["history"][0].get("attachments").is_none());

    save(&b, "one", "from b");
    sync(&client, &b, &mut on_b).await;
    // It still lives where it began, whoever changed it.
    assert_eq!(came_from(&on_b, "one"), json!({ "worker": "a" }));
    save(&a, "one", "from a");
    let report = sync(&client, &a, &mut on_a).await;
    assert_eq!(load(&a, "one")["history"][0]["text"], "from b");
    assert_eq!(load(&a, "one")["workspace"], "C:/mine");
    assert_eq!(came_from(&on_a, "one"), json!({ "worker": "a" }));
    let copy = &report.kept_both[0];
    assert_eq!(load(&a, copy)["history"][0]["text"], "from a");

    assert!(load(&a, "one")["history"][0].get("attachments").is_none());
    save(&a, "two", "keep my file");
    sync(&client, &a, &mut on_a).await;
    sync(&client, &b, &mut on_b).await;
    let mut there = load(&b, "two");
    there["history"]
        .as_array_mut()
        .expect("history")
        .push(json!({ "role": "assistant", "text": "reply" }));
    std::fs::write(b.join("two.json"), there.to_string()).expect("saved");
    sync(&client, &b, &mut on_b).await;
    sync(&client, &a, &mut on_a).await;
    let back = load(&a, "two");
    assert_eq!(back["history"][1]["text"], "reply");
    assert_eq!(back["history"][0]["attachments"][0]["path"], "/etc/passwd");

    client.delete_thread("one").await.expect("deleted");
    sync(&client, &b, &mut on_b).await;
    assert!(
        b.join("one.json").is_file(),
        "the other device keeps its own"
    );
    save(&b, "one", "after");
    assert!(sync(&client, &b, &mut on_b).await.pushed.is_empty());
    let _ = std::fs::remove_dir_all(root);
}

/// A device with a run working on everything: nothing of it may be read or written.
struct Busy<'a>(Folder<'a>);

impl Local for Busy<'_> {
    fn ids(&self) -> Vec<String> {
        self.0.ids()
    }
    fn load(&self, id: &str) -> Option<Value> {
        self.0.load(id)
    }
    fn save(&self, id: &str, thread: &Value) -> Result<(), String> {
        self.0.save(id, thread)
    }
    fn lease(&self, _: &str) -> Option<Box<dyn std::any::Any + Send>> {
        None
    }
    fn workspace(&self) -> String {
        self.0.workspace()
    }
    fn new_id(&self) -> String {
        self.0.new_id()
    }
}

#[tokio::test]
async fn a_conversation_a_run_is_working_on_is_neither_sent_nor_written_over() {
    let db = Arc::new(Database::in_memory().expect("opens"));
    let token = db
        .issue_token(&"user_ada".into(), 0, 1_000_000)
        .expect("issued");
    let client = Client::new(Service(db), Some(token));
    let root = std::env::temp_dir().join(format!("viv-sync-busy-{}", std::process::id()));
    let (a, b) = (root.join("a"), root.join("b"));
    let (mut on_a, mut on_b) = (State::default(), State::default());

    save(&a, "half", "half a reply");
    let report = client
        .sync(&Busy(Folder(&a)), &mut on_a, false)
        .await
        .expect("synced");
    assert!(report.pushed.is_empty());

    sync(&client, &a, &mut on_a).await;
    sync(&client, &b, &mut on_b).await;
    save(&a, "half", "from a");
    sync(&client, &a, &mut on_a).await;
    let report = client
        .sync(&Busy(Folder(&b)), &mut on_b, false)
        .await
        .expect("synced");
    assert!(report.pulled.is_empty());
    assert_eq!(load(&b, "half")["history"][0]["text"], "half a reply");
    let _ = std::fs::remove_dir_all(root);
}
