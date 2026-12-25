//! Two devices with the real memory, and the real service, in memory.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_facts::deeds::Deed;
use vivianne_facts::facts::{Ask, List, Memory};
use vivianne_hub::sqlite::Database;

use crate::memory::Kept;
use crate::sync_tests::Service;
use crate::{Client, Error, Request, Transport};

struct Device(Mutex<Memory>);

impl Device {
    fn new() -> Self {
        Self(Mutex::new(Memory::fresh().expect("opens")))
    }
    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.0.lock().expect("held")
    }
    fn does(&self, deed: Value) -> Value {
        let deed: Deed = serde_json::from_value(deed).expect("a deed");
        self.memory().tell(&[deed]).expect("done").remove(0)
    }
    fn says(&self, about: &str, slot: &str, value: &str, text: &str) {
        self.does(json!({ "do": "remember", "args": { "about": about, "slot": slot, "value": value, "text": text },
            "heard": { "lines": [text] } }));
    }
    fn knows(&self, request: &str) -> Vec<String> {
        let ask = Ask {
            request,
            limit: 5,
            as_of: None,
        };
        let found = self.memory().recall(&ask).expect("read");
        found.hits.into_iter().map(|h| h.text).collect()
    }
}

#[async_trait]
impl Kept for Device {
    type List = List;
    fn part(&self) -> &'static str {
        "life"
    }
    async fn join(&self) -> Result<(), String> {
        self.memory().join().map_err(|e| e.to_string())
    }
    async fn next(&self) -> Result<Option<List>, String> {
        self.memory().next_list().map_err(|e| e.to_string())
    }
    async fn sent(&self, list: List, replies: Vec<Value>) -> Result<(), String> {
        self.memory()
            .sent(&list, &replies)
            .map_err(|e| e.to_string())
    }
    async fn held(&self) -> Result<u64, String> {
        self.memory().joined_at().map_err(|e| e.to_string())
    }
    async fn take(&self, packed: Vec<u8>, rev: u64) -> Result<bool, String> {
        Ok(self.memory().take_over(&packed, rev)?.is_some())
    }
}

/// Says no to every change while `full`.
#[derive(Clone)]
struct Line(Service, Arc<AtomicBool>);

#[async_trait]
impl Transport for Line {
    async fn send(&self, request: &Request, bearer: Option<&str>) -> Result<(u16, Value), String> {
        if request.method == "POST" && self.1.load(Ordering::SeqCst) {
            return Ok((413, json!({ "error": "your memory is full" })));
        }
        self.0.send(request, bearer).await
    }
}

fn signed_in() -> (Client<Line>, Arc<AtomicBool>) {
    let db = Arc::new(Database::in_memory().expect("opens"));
    let token = db
        .issue_token(&"user_ada".into(), 0, 1_000_000)
        .expect("issued");
    let full = Arc::new(AtomicBool::new(false));
    (
        Client::new(Line(Service(db), full.clone()), Some(token)),
        full,
    )
}

#[tokio::test]
async fn two_devices_come_to_remember_the_same_and_to_forget_the_same() {
    let (client, _) = signed_in();
    let (desk, laptop) = (Device::new(), Device::new());
    desk.says("Oriel", "relationship", "cousin", "Oriel is my cousin");
    laptop.says("me", "plays", "oboe", "I play the oboe");
    for device in [&desk, &laptop, &desk] {
        client.sync_memory(device).await.expect("synced");
    }
    for device in [&desk, &laptop] {
        assert_eq!(device.knows("who is Oriel"), ["Oriel is my cousin"]);
        assert_eq!(device.knows("what do I play"), ["I play the oboe"]);
    }
    assert!(
        !client.sync_memory(&desk).await.expect("synced"),
        "nothing new, nothing fetched"
    );

    laptop.does(json!({ "do": "unsay", "text": "I play the oboe" }));
    for device in [&laptop, &desk] {
        client.sync_memory(device).await.expect("synced");
    }
    assert!(desk.knows("what do I play").is_empty());

    client.erase_memory("life").await.expect("emptied");
    client.sync_memory(&desk).await.expect("synced");
    assert!(desk.knows("who is Oriel").is_empty());
}

#[tokio::test]
async fn what_the_service_will_not_take_is_kept_here_and_sent_later() {
    let (client, full) = signed_in();
    let (desk, laptop) = (Device::new(), Device::new());
    client.sync_memory(&desk).await.expect("joined");
    laptop.says("me", "plays", "oboe", "I play the oboe");
    client.sync_memory(&laptop).await.expect("synced");

    full.store(true, Ordering::SeqCst);
    desk.says("Oriel", "relationship", "cousin", "Oriel is my cousin");
    let why = client.sync_memory(&desk).await.expect_err("full");
    assert_eq!(why, Error::Refused("your memory is full".to_owned()));
    assert_eq!(desk.knows("who is Oriel"), ["Oriel is my cousin"]);

    full.store(false, Ordering::SeqCst);
    client.sync_memory(&desk).await.expect("synced");
    client.sync_memory(&laptop).await.expect("synced");
    assert_eq!(laptop.knows("who is Oriel"), ["Oriel is my cousin"]);
    assert_eq!(desk.knows("what do I play"), ["I play the oboe"]);
}
