//! The app around its conversations, against the offline provider. Each test runs in a process of its own with a
//! temporary `VIV_HOME`.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::pedantic)] // tests assert by panicking

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use vivianne_core::Thinking;
use vivianne_host::app::{App, AppUpdate};
use vivianne_host::chat::controller::{Chat, Message};

mod agents;
#[path = "../support/home.rs"]
mod home;
mod schedule;
mod sync;
mod threads;

pub use home::in_own_home;

pub struct World {
    pub app: Arc<App>,
    pub updates: UnboundedReceiver<AppUpdate>,
    pub home: PathBuf,
    pub runtime: Arc<Runtime>,
}

impl std::fmt::Debug for World {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("World").finish_non_exhaustive()
    }
}

pub fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(std::env::var_os("VIV_HOME").unwrap()).join(name);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

pub fn world() -> World {
    let runtime = Arc::new(Runtime::new().unwrap());
    let (tx, updates) = unbounded_channel();
    let app = App::new(runtime.clone(), folder("alpha"), tx).unwrap();
    World {
        app,
        updates,
        home: folder(""),
        runtime,
    }
}

pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(60), "never: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Says something in a thread and waits for the turn to end, which saves it.
pub fn say(chat: &Arc<Chat>, text: &str) {
    chat.send(Message::words(text, Thinking::default()));
    until("the turn ends", || !chat.is_running());
}

/// The ids the person is to be taken to, among what was announced so far.
pub fn shown(updates: &[AppUpdate]) -> Vec<String> {
    updates
        .iter()
        .filter_map(|update| match update {
            AppUpdate::Show(id) => Some(id.clone()),
            _ => None,
        })
        .collect()
}

/// Everything announced so far.
pub fn told(updates: &mut UnboundedReceiver<AppUpdate>) -> Vec<AppUpdate> {
    std::iter::from_fn(|| updates.try_recv().ok()).collect()
}

/// The ids announced as opened, so far.
pub fn opened(updates: &mut UnboundedReceiver<AppUpdate>) -> Vec<String> {
    std::iter::from_fn(|| updates.try_recv().ok())
        .filter_map(|update| match update {
            AppUpdate::Opened(id) => Some(id),
            AppUpdate::Lists | AppUpdate::Show(_) => None,
        })
        .collect()
}
