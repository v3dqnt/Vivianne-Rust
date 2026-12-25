//! The app's own sync, against the real service on this machine: a finished reply is sent without anyone asking, and
//! an open chat takes what another device added.

use std::any::Any;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::runtime::Runtime;
use vivianne_hub::backend::Backend as _;
use vivianne_hub::sqlite::Database;
use vivianne_hub::threads::Threads as _;
use vivianne_hub_client::sync::{Local, State};
use vivianne_hub_client::{Client, Http};

use crate::{say, until, world};

const CHILD: &str = "VIV_HOST_SYNC_CHILD";

/// Another device: its conversations are only in memory.
#[derive(Default)]
struct Elsewhere(Mutex<HashMap<String, Value>>);

impl Local for Elsewhere {
    fn ids(&self) -> Vec<String> {
        self.0.lock().unwrap().keys().cloned().collect()
    }
    fn load(&self, id: &str) -> Option<Value> {
        self.0.lock().unwrap().get(id).cloned()
    }
    fn save(&self, id: &str, thread: &Value) -> Result<(), String> {
        self.0.lock().unwrap().insert(id.to_owned(), thread.clone());
        Ok(())
    }
    fn lease(&self, _: &str) -> Option<Box<dyn Any + Send>> {
        Some(Box::new(()))
    }
    fn workspace(&self) -> String {
        String::new()
    }
    fn new_id(&self) -> String {
        "copy".to_owned()
    }
}

/// The service in this process, and the app in one of its own with a temporary home that points at it. The child is
/// given its token directly, which only a service on this machine allows, so no keychain is read.
#[test]
fn the_app_sends_replies_and_open_chats_take_what_came_from_elsewhere() {
    if std::env::var_os(CHILD).is_some() {
        return in_the_app();
    }
    let runtime = Runtime::new().unwrap();
    let db = Arc::new(Database::in_memory().unwrap());
    let user = "user_ada".into();
    let token = db.issue_token(&user, now_ms(), 3_600_000).unwrap();
    let listener = runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    runtime.spawn(vivianne_hub::server::serve(
        listener,
        db.clone(),
        std::future::pending(),
    ));
    let home = std::env::temp_dir().join(format!("viv-host-sync-{}", std::process::id()));
    std::fs::create_dir_all(home.join("agent")).unwrap();
    std::fs::write(
        home.join("agent/settings.json"),
        json!({ "projects_hub_url": address }).to_string(),
    )
    .unwrap();
    let test = std::thread::current().name().unwrap().to_owned();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &test, "--nocapture"])
        .env(CHILD, "1")
        .env("VIV_HOME", &home)
        .env("VIV_DEMO", "1")
        .env("VIV_HUB_TOKEN", &token)
        .status()
        .unwrap();
    let sent = db.threads_of(&user).unwrap().len();
    let _ = std::fs::remove_dir_all(&home);
    assert!(status.success(), "the app's side failed");
    assert_eq!(sent, 2);
}

fn now_ms() -> u64 {
    let since = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    u64::try_from(since.as_millis()).unwrap()
}

/// The service counts requests, so it is not asked many times a second.
fn pause() {
    std::thread::sleep(std::time::Duration::from_secs(2));
}

fn in_the_app() {
    let home = PathBuf::from(std::env::var_os("VIV_HOME").unwrap());
    let token = std::env::var("VIV_HUB_TOKEN").unwrap();
    let settings: Value =
        serde_json::from_slice(&std::fs::read(home.join("agent/settings.json")).unwrap()).unwrap();
    let address = settings["projects_hub_url"].as_str().unwrap().to_owned();

    vivianne_host::sync::turn_on().unwrap();
    let world = world();
    let chat = world.app.new_thread().unwrap();
    let id = chat.thread_id();
    vivianne_host::sync::start(world.app.clone());
    say(&chat, "hello from this device");

    let other = Client::new(Http::new(&address).unwrap(), Some(token));
    let device = Elsewhere::default();
    let mut state = State::default();
    until("the reply is sent by itself", || {
        pause();
        world
            .runtime
            .block_on(other.sync(&device, &mut state, true))
            .unwrap();
        // Both the question and its answer.
        device
            .load(&id)
            .is_some_and(|t| t["history"].as_array().is_some_and(|h| h.len() >= 2))
    });

    let mut thread = device.load(&id).unwrap();
    let mut added = thread["history"][0].clone();
    added["text"] = json!("added on the other device");
    thread["history"].as_array_mut().unwrap().push(added);
    device.save(&id, &thread).unwrap();
    let report = world
        .runtime
        .block_on(other.sync(&device, &mut state, true))
        .unwrap();
    assert_eq!(report.pushed, [id.clone()], "{:?}", report.skipped);

    // A reply in another chat is what wakes the app's sync.
    say(&world.app.new_thread().unwrap(), "a second conversation");
    until("the open chat shows it", || {
        format!("{:?}", chat.items()).contains("added on the other device")
    });
    until("the second one is sent too", || {
        pause();
        world
            .runtime
            .block_on(other.sync(&device, &mut state, true))
            .unwrap();
        device.ids().len() == 2
    });
}
