//! A whole conversation through the host, against the offline provider. Each test runs in a process of its own with a
//! temporary `VIV_HOME`, since where the app saves is read from the environment.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::pedantic)] // tests assert by panicking

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use vivianne_core::Thinking;
use vivianne_host::chat::controller::{Chat, ChatUpdate, Message};
use vivianne_host::chat::session::Session as ChatSession;
use vivianne_host::chat::setup::agent_with;
use vivianne_providers::Provider;
use vivianne_providers::env::Selection;

mod alerts;
mod commands;
mod controls;
mod figures;
mod run;
mod steps;
mod undo;

const CHILD: &str = "VIV_HOST_TEST_CHILD";

/// `true` in the child, which has a home of its own. In the parent it runs the child and checks it passed.
pub fn in_own_home() -> bool {
    // A test's thread is named by its path, which is what `--exact` takes.
    let current = std::thread::current();
    let test = current.name().unwrap();
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let home = std::env::temp_dir().join(format!("viv-host-{}-{}", test.replace(':', "-"), std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(CHILD, "1")
        .env("VIV_HOME", &home)
        .status()
        .unwrap();
    let _ = std::fs::remove_dir_all(&home);
    assert!(status.success(), "{test} failed in its own home");
    false
}

pub struct World {
    pub chat: Arc<Chat>,
    pub updates: UnboundedReceiver<ChatUpdate>,
    _runtime: Arc<Runtime>,
}

pub fn world(provider: Arc<dyn Provider>) -> World {
    let workspace: PathBuf = std::env::var_os("VIV_HOME").map(PathBuf::from).unwrap().join("project");
    std::fs::create_dir_all(&workspace).unwrap();
    let runtime = Arc::new(Runtime::new().unwrap());
    let agent = agent_with(provider, "demo", &workspace);
    let session = ChatSession::new(agent, runtime.clone(), workspace.clone());
    let (tx, updates) = unbounded_channel();
    let selection = Selection { provider: "demo".to_owned(), model: "demo".to_owned() };
    let chat = Chat::new(session, selection, workspace, tx);
    World { chat, updates, _runtime: runtime }
}

pub fn text(words: &str) -> Message {
    Message { text: words.to_owned(), quotes: Vec::new(), attachments: Vec::new(), thinking: Thinking::Off }
}

/// Everything sent up to and including the end of a run.
pub fn finished(updates: &mut UnboundedReceiver<ChatUpdate>) -> Vec<ChatUpdate> {
    let mut seen = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match updates.try_recv() {
            Ok(update) => {
                let end = update == ChatUpdate::Running(false);
                seen.push(update);
                if end {
                    return seen;
                }
            }
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
        assert!(Instant::now() < deadline, "the run did not end: {seen:?}");
    }
}
