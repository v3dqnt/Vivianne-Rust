//! What a run changed in the project, undoing it, and going back to before a message.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures::stream;
use serde_json::json;
use vivianne_core::{Mode, Role, ToolCall};
use vivianne_host::chat::controller::ChatUpdate;
use vivianne_host::chat::items::Item;
use vivianne_providers::{ChatEvent, ChatRequest, EventStream, Provider, ProviderError};

use crate::{World, finished, in_own_home, text, world};

/// Writes a file named after what it was asked, then says it did.
#[derive(Debug)]
struct Writes;

#[async_trait]
impl Provider for Writes {
    fn id(&self) -> &'static str {
        "demo"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        let last = request.messages.last().unwrap();
        let mut events = Vec::new();
        if last.role == Role::Tool {
            events.push(ChatEvent::Text("Written.".to_owned()));
        } else {
            let asked = request
                .messages
                .iter()
                .rev()
                .find(|m| m.is_typed())
                .unwrap();
            let name = if asked.text.contains("second") {
                "second.txt"
            } else {
                "first.txt"
            };
            events.push(ChatEvent::ToolCall(ToolCall {
                id: name.to_owned(),
                name: "write".to_owned(),
                args: json!({"path": name, "content": "hello"}),
            }));
        }
        events.push(ChatEvent::Done);
        Ok(Box::pin(stream::iter(events.into_iter().map(Ok))))
    }
}

fn project() -> PathBuf {
    PathBuf::from(std::env::var_os("VIV_HOME").unwrap()).join("project")
}

fn writer() -> World {
    let w = world(Arc::new(Writes));
    let made = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(project())
        .status()
        .unwrap();
    assert!(made.success());
    w.chat.set_mode(Mode::Auto);
    w
}

fn next(w: &mut World, wanted: impl Fn(&ChatUpdate) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match w.updates.try_recv() {
            Ok(update) if wanted(&update) => return,
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
        assert!(
            Instant::now() < deadline,
            "it never came: {:?}",
            w.chat.items()
        );
    }
}

fn undoable(update: &ChatUpdate) -> bool {
    matches!(update, ChatUpdate::Changes { undoable: true, .. })
}

#[test]
fn what_a_run_wrote_can_be_undone() {
    if !in_own_home() {
        return;
    }
    let mut w = writer();
    w.chat.send(text("first"));
    finished(&mut w.updates);
    next(&mut w, undoable);
    assert!(project().join("first.txt").exists());
    w.chat.undo_last_run();
    next(&mut w, |u| {
        matches!(u, ChatUpdate::Appended(Item::Notice(_) | Item::Alert(..)))
    });
    assert!(
        !project().join("first.txt").exists(),
        "{:?}",
        w.chat.items()
    );
}

#[test]
fn going_back_to_before_a_message_cuts_the_conversation_and_puts_its_files_back() {
    if !in_own_home() {
        return;
    }
    let mut w = writer();
    w.chat.send(text("first"));
    finished(&mut w.updates);
    w.chat.send(text("second"));
    finished(&mut w.updates);
    let at = w
        .chat
        .items()
        .iter()
        .position(|i| *i == Item::User("second".to_owned()))
        .unwrap();
    assert_eq!(w.chat.message_text(at).as_deref(), Some("second"));
    w.chat.rewind(at);
    next(&mut w, |u| *u == ChatUpdate::Copy("second".to_owned()));
    next(
        &mut w,
        |u| matches!(u, ChatUpdate::Appended(Item::Notice(said)) if said.starts_with("Went back.")),
    );
    assert!(!w.chat.items().contains(&Item::User("second".to_owned())));
    assert!(project().join("first.txt").exists(), "{:?}", w.chat.items());
    assert!(
        !project().join("second.txt").exists(),
        "{:?}",
        w.chat.items()
    );
    let saved = vivianne_runtime::store::load(&w.chat.thread_id()).expect("saved");
    assert!(!saved.history.iter().any(|m| m.text == "second"));
}
