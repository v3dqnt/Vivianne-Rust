//! A whole conversation through the host, against the offline provider. Each test runs in a process of its own with a
//! temporary `VIV_HOME`, since where the app saves is read from the environment.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::pedantic)] // tests assert by panicking

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use vivianne_core::Thinking;
use vivianne_host::chat::controller::{Chat, ChatUpdate, Message};
use vivianne_host::chat::demo::Demo;
use vivianne_host::chat::items::{Item, NoticeKind};
use vivianne_host::chat::session::Session as ChatSession;
use vivianne_host::chat::setup::agent_with;
use vivianne_providers::env::Selection;
use vivianne_providers::{ChatRequest, EventStream, Provider, ProviderError};

const CHILD: &str = "VIV_HOST_TEST_CHILD";

/// `true` in the child, which has a home of its own. In the parent it runs the child and checks it passed.
fn in_own_home(test: &str) -> bool {
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let home = std::env::temp_dir().join(format!("viv-host-{test}-{}", std::process::id()));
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

struct World {
    chat: Arc<Chat>,
    updates: UnboundedReceiver<ChatUpdate>,
    _runtime: Arc<Runtime>,
}

fn world(provider: Arc<dyn Provider>) -> World {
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

fn text(words: &str) -> Message {
    Message { text: words.to_owned(), quotes: Vec::new(), attachments: Vec::new(), thinking: Thinking::Off }
}

/// Everything sent up to and including the end of a run.
fn finished(updates: &mut UnboundedReceiver<ChatUpdate>) -> Vec<ChatUpdate> {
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

#[derive(Debug)]
struct Panics;

#[async_trait]
impl Provider for Panics {
    fn id(&self) -> &'static str {
        "demo"
    }

    async fn stream(&self, _: &ChatRequest) -> Result<EventStream, ProviderError> {
        panic!("the provider broke");
    }
}

#[test]
fn a_message_is_answered_and_the_thread_is_saved() {
    if !in_own_home("a_message_is_answered_and_the_thread_is_saved") {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat.send(text("hi"));
    finished(&mut w.updates);
    let items = w.chat.items();
    assert_eq!(items[0], Item::User("hi".to_owned()));
    assert_eq!(items.iter().filter(|i| matches!(i, Item::Tool(_))).count(), 8);
    assert!(matches!(items.last(), Some(Item::Assistant(t)) if t.starts_with("That is the lay of the land")));
    assert!(!w.chat.is_running());
    let saved = vivianne_runtime::store::load(&w.chat.thread_id()).expect("saved");
    assert!(saved.history.iter().any(|m| m.text == "hi"));
}

#[test]
fn a_run_whose_task_dies_leaves_the_chat_usable() {
    if !in_own_home("a_run_whose_task_dies_leaves_the_chat_usable") {
        return;
    }
    let mut w = world(Arc::new(Panics));
    w.chat.send(text("hi"));
    finished(&mut w.updates);
    assert_eq!(
        w.chat.items().last(),
        Some(&Item::Alert(
            NoticeKind::Error,
            "The reply stopped unexpectedly. Your message was not kept; send it again.".to_owned()
        ))
    );
    assert!(!w.chat.is_running());
    w.chat.send(text("again"));
    assert!(finished(&mut w.updates).contains(&ChatUpdate::Running(true)));
}

#[test]
fn a_run_finishes_and_saves_when_nobody_listens() {
    if !in_own_home("a_run_finishes_and_saves_when_nobody_listens") {
        return;
    }
    let w = world(Arc::new(Demo));
    drop(w.updates);
    w.chat.send(text("hi"));
    let deadline = Instant::now() + Duration::from_secs(60);
    while w.chat.is_running() {
        assert!(Instant::now() < deadline, "the run did not end");
        std::thread::sleep(Duration::from_millis(10));
    }
    let saved = vivianne_runtime::store::load(&w.chat.thread_id()).expect("saved");
    assert!(saved.history.iter().any(|m| m.text.starts_with("That is the lay of the land")));
}

#[test]
fn a_second_send_while_running_steers() {
    if !in_own_home("a_second_send_while_running_steers") {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat.send(text("first"));
    w.chat.send(text("second"));
    let seen = finished(&mut w.updates);
    assert_eq!(seen.iter().filter(|u| **u == ChatUpdate::Running(true)).count(), 1);
    let items = w.chat.items();
    assert!(items.contains(&Item::User("first".to_owned())));
    assert!(items.contains(&Item::User("second".to_owned())));
}

#[test]
fn a_stopped_run_says_so_and_stays_stopped() {
    if !in_own_home("a_stopped_run_says_so_and_stays_stopped") {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat.send(text("hi"));
    w.chat.cancel();
    finished(&mut w.updates);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(w.chat.items().last(), Some(&Item::Notice("Stopped.".to_owned())));
    assert!(!w.chat.is_running());
}
