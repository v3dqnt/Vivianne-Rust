//! What is said on the desktop while the window is not in front, and what the person answers there.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures::stream;
use serde_json::json;
use vivianne_core::{Role, ToolCall};
use vivianne_host::chat::controller::ChatUpdate;
use vivianne_host::notify::{Choice, Note, Quick};
use vivianne_providers::{ChatEvent, ChatRequest, EventStream, Provider, ProviderError};

use crate::{World, finished, in_own_home, text, world};

/// Writes one file, then says it did.
#[derive(Debug)]
struct WritesOnce;

#[async_trait]
impl Provider for WritesOnce {
    fn id(&self) -> &'static str {
        "demo"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        let done = request.messages.iter().any(|m| m.role == Role::Tool);
        let event = if done {
            ChatEvent::Text("Written.".to_owned())
        } else {
            ChatEvent::ToolCall(ToolCall {
                id: "one".to_owned(),
                name: "write".to_owned(),
                args: json!({"path": "made.txt", "content": "hello"}),
            })
        };
        Ok(Box::pin(stream::iter([Ok(event), Ok(ChatEvent::Done)])))
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("VIV_HOME").unwrap())
}

fn note(w: &mut World, quick: Quick) -> Note {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match w.updates.try_recv() {
            Ok(ChatUpdate::Notify(note)) if note.quick == quick => return note,
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
        assert!(
            Instant::now() < deadline,
            "no notification: {:?}",
            w.chat.items()
        );
    }
}

#[test]
fn a_request_made_behind_the_window_is_notified_and_can_be_approved_there() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(WritesOnce));
    w.chat.set_focused(false);
    w.chat.send(text("write it"));
    let asked = note(&mut w, Quick::ApproveReject);
    assert_eq!(asked.title, "Vivianne needs your approval");
    w.chat.chosen(&asked.tag, Choice::Approve);
    finished(&mut w.updates);
    assert!(
        home().join("project").join("made.txt").exists(),
        "{:?}",
        w.chat.items()
    );
}

#[test]
fn a_finished_reply_is_notified_behind_the_window_when_asked_for() {
    if !in_own_home() {
        return;
    }
    std::fs::create_dir_all(home().join("agent")).unwrap();
    std::fs::write(
        home().join("agent").join("settings.json"),
        r#"{"notifications":{"enabled":true}}"#,
    )
    .unwrap();
    let mut w = world(Arc::new(WritesOnce));
    w.chat.set_mode(vivianne_core::Mode::Auto);
    w.chat.set_focused(false);
    w.chat.send(text("write it"));
    assert_eq!(note(&mut w, Quick::Reply).body, "Written.");
}

#[test]
fn nothing_is_notified_while_the_window_is_in_front() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(WritesOnce));
    w.chat.set_mode(vivianne_core::Mode::Auto);
    w.chat.send(text("write it"));
    let mut seen = finished(&mut w.updates);
    std::thread::sleep(Duration::from_millis(500));
    while let Ok(update) = w.updates.try_recv() {
        seen.push(update);
    }
    assert!(!seen.iter().any(|u| matches!(u, ChatUpdate::Notify(_))));
}

#[test]
fn clicking_a_notification_asks_the_window_to_come_forward() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(WritesOnce));
    // A chat names its model as it opens.
    while w.updates.try_recv().is_ok() {}
    w.chat.chosen("any", Choice::Open);
    assert_eq!(w.updates.try_recv(), Ok(ChatUpdate::Front));
}

#[test]
fn a_window_seen_to_be_behind_is_notified_though_nothing_said_so() {
    if !in_own_home() {
        return;
    }
    vivianne_host::notify::look_with(|| false);
    let mut w = world(Arc::new(WritesOnce));
    w.chat.send(text("write it"));
    let asked = note(&mut w, Quick::ApproveReject);
    w.chat.chosen(&asked.tag, Choice::Reject);
    finished(&mut w.updates);
}
