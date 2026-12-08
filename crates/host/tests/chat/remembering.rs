//! A project's memory through a whole chat: written after a turn and at condensing, and brought back for the next.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use vivianne_core::context::ContextSource;
use vivianne_providers::{ChatEvent, ChatRequest, EventStream, Provider, ProviderError};

use crate::{World, finished, in_own_home, text, world};

/// Answers every request with a long reply, keeps what it was sent, and refuses once as too large when told to.
#[derive(Debug, Default)]
struct Recording {
    sent: Mutex<Vec<ChatRequest>>,
    overflow: AtomicBool,
}

#[async_trait]
impl Provider for Recording {
    fn id(&self) -> &'static str {
        "demo"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        self.sent.lock().unwrap().push(request.clone());
        let condensing = request
            .system
            .as_deref()
            .is_some_and(|s| s.starts_with("You are compacting"));
        if !condensing && self.overflow.swap(false, Ordering::SeqCst) {
            return Err(ProviderError::Failed(
                "400: maximum context length is 8192 tokens".to_owned(),
            ));
        }
        let reply = if condensing {
            "The user releases by tagging.".to_owned()
        } else {
            format!(
                "We tag, then the pipeline publishes. {}",
                "detail ".repeat(400)
            )
        };
        Ok(Box::pin(futures::stream::iter([
            Ok(ChatEvent::Text(reply)),
            Ok(ChatEvent::Done),
        ])))
    }
}

fn project() -> String {
    std::path::PathBuf::from(std::env::var_os("VIV_HOME").unwrap())
        .join("project")
        .display()
        .to_string()
}

fn remembering() -> (World, Arc<Recording>) {
    let provider = Arc::new(Recording::default());
    let w = world(provider.clone());
    block_on(vivianne_memory::enable(&project())).unwrap();
    (w, provider)
}

fn block_on<T>(work: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Runtime::new().unwrap().block_on(work)
}

fn notes() -> Vec<String> {
    block_on(vivianne_memory::store::recent_by_kind(
        &project(),
        "auto",
        50,
    ))
    .unwrap()
    .into_iter()
    .map(|e| e.text)
    .collect()
}

fn say(w: &mut World, words: &str) {
    w.chat.send(text(words));
    finished(&mut w.updates);
}

#[test]
fn every_turn_is_noted_and_comes_back_with_a_later_request() {
    if !in_own_home() {
        return;
    }
    let (mut w, provider) = remembering();
    say(&mut w, "how do we release?");
    let noted = notes();
    assert_eq!(noted.len(), 1, "{noted:?}");
    assert!(
        noted[0].starts_with("Asked: how do we release?. Result: We tag"),
        "{noted:?}"
    );

    // The same conversation has it already; another one is told.
    let mut w = crate::world(provider.clone());
    say(&mut w, "release the new version");
    // What memory brought is shown as a row of its own, "Recalled from memory", and never inside a message.
    let items = w.chat.items();
    let rows = items
        .iter()
        .filter(|i| format!("{i:?}").contains("<recalled_memory>"))
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 1, "{items:?}");
    assert!(
        format!("{:?}", rows[0]).contains("memory_recall"),
        "{rows:?}"
    );
    let sent = provider.sent.lock().unwrap();
    let last = sent.last().unwrap();
    let brought = last
        .messages
        .iter()
        .find(|m| m.context == Some(ContextSource::Memory))
        .expect("memory went in with the request");
    assert!(
        brought.text.contains("how do we release?"),
        "{}",
        brought.text
    );
    // The model is told memory is there, and has the tools only when the services run (not in this test).
    assert!(
        last.messages
            .iter()
            .any(|m| m.text.contains("<core_memory>"))
            || last
                .system
                .as_deref()
                .is_some_and(|s| s.contains("<core_memory>"))
    );
}

#[test]
fn nothing_is_noted_or_brought_in_while_memory_is_off() {
    if !in_own_home() {
        return;
    }
    let provider = Arc::new(Recording::default());
    let mut w = world(provider.clone());
    say(&mut w, "how do we release?");
    assert!(
        !std::path::Path::new(&project())
            .join(".viv")
            .join("memory")
            .join("memory.db")
            .exists()
    );
    assert!(provider.sent.lock().unwrap().iter().all(|r| {
        r.messages
            .iter()
            .all(|m| m.context != Some(ContextSource::Memory))
    }));
}

#[test]
fn what_a_long_conversation_is_condensed_to_is_noted() {
    if !in_own_home() {
        return;
    }
    let (mut w, provider) = remembering();
    for words in ["one", "two", "three", "four", "five"] {
        say(&mut w, words);
    }
    provider.overflow.store(true, Ordering::SeqCst);
    say(&mut w, "six");
    let deadline = Instant::now() + Duration::from_secs(20);
    // The note is written beside the run, not in it.
    while !notes()
        .iter()
        .any(|n| n.starts_with("Earlier in a long conversation: "))
    {
        assert!(Instant::now() < deadline, "{:?}", notes());
        std::thread::sleep(Duration::from_millis(50));
    }
    // The run that was condensed is still noted for what it was asked.
    assert!(
        notes()
            .iter()
            .any(|n| n.starts_with("Asked: six. Result: We tag")),
        "{:?}",
        notes()
    );
}
