//! Sending, answering, stopping, and a run that goes wrong.

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use vivianne_host::chat::controller::{ChatUpdate, Taken};
use vivianne_host::chat::demo::Demo;
use vivianne_host::chat::items::{Item, NoticeKind};
use vivianne_providers::{ChatRequest, EventStream, Provider, ProviderError};

use crate::{finished, in_own_home, text, world};

#[derive(Debug)]
pub struct Panics;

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
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat.send(text("hi"));
    finished(&mut w.updates);
    let items = w.chat.items();
    assert_eq!(items[0], Item::User("hi".to_owned()));
    assert_eq!(
        items.iter().filter(|i| matches!(i, Item::Tool(_))).count(),
        8
    );
    assert!(
        matches!(items.last(), Some(Item::Assistant(t)) if t.starts_with("That is the lay of the land"))
    );
    assert!(!w.chat.is_running());
    let saved = vivianne_runtime::store::load(&w.chat.thread_id()).expect("saved");
    assert!(saved.history.iter().any(|m| m.text == "hi"));
}

#[test]
fn a_run_whose_task_dies_leaves_the_chat_usable() {
    if !in_own_home() {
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
    if !in_own_home() {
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
    assert!(
        saved
            .history
            .iter()
            .any(|m| m.text.starts_with("That is the lay of the land"))
    );
}

/// Holds the run's first answer until it is let go, and keeps the words of every request the run itself made.
#[derive(Debug, Default)]
struct Gated {
    open: std::sync::atomic::AtomicBool,
    seen: std::sync::Mutex<Vec<String>>,
}

#[async_trait]
impl Provider for Gated {
    fn id(&self) -> &'static str {
        "demo"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        // The thread's name is asked for beside the run, without tools: only the run's own calls are held.
        if !request.tools.is_empty() {
            self.seen.lock().unwrap().push(
                request
                    .messages
                    .iter()
                    .map(|m| m.text.clone())
                    .collect::<Vec<_>>()
                    .join("|"),
            );
            let deadline = Instant::now() + Duration::from_secs(30);
            while !self.open.load(std::sync::atomic::Ordering::SeqCst) && Instant::now() < deadline
            {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
        let events = [
            Ok(vivianne_providers::ChatEvent::Text("Done.".into())),
            Ok(vivianne_providers::ChatEvent::Done),
        ];
        Ok(Box::pin(futures::stream::iter(events)))
    }
}

fn queue_of(updates: &[ChatUpdate]) -> Option<Vec<vivianne_host::chat::controller::QueuedMessage>> {
    updates.iter().rev().find_map(|u| match u {
        ChatUpdate::Queue(q) => Some(q.clone()),
        _ => None,
    })
}

#[test]
fn a_message_said_during_a_turn_waits_and_is_sent_when_it_ends() {
    if !in_own_home() {
        return;
    }
    let provider = Arc::new(Gated::default());
    let mut w = world(provider.clone());
    assert_eq!(w.chat.send(text("first")), Taken::All);
    // A run that is going takes the words only, and nothing when there are none.
    assert_eq!(w.chat.send(text("  ")), Taken::Nothing);
    assert_eq!(w.chat.send(text("second")), Taken::Words);
    assert_eq!(w.chat.send(text("third")), Taken::Words);
    // Queued, not said: the transcript and the agent have not got them.
    assert!(!w.chat.items().contains(&Item::User("second".to_owned())));
    provider
        .open
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let mut seen = finished(&mut w.updates);
    // The end of the turn sent what waited, as one message and the next turn.
    seen.extend(finished(&mut w.updates));
    assert_eq!(
        seen.iter()
            .filter(|u| **u == ChatUpdate::Running(true))
            .count(),
        2,
        "the first turn, then the one the end of it sent: {seen:?}"
    );
    assert_eq!(queue_of(&seen), Some(Vec::new()));
    let items = w.chat.items();
    assert!(
        items.contains(&Item::User("second\n\nthird".to_owned())),
        "{items:?}"
    );
    let seen_by_model = provider.seen.lock().unwrap().clone();
    assert!(!seen_by_model[0].contains("second"), "{seen_by_model:?}");
    assert!(seen_by_model.last().unwrap().contains("second\n\nthird"));
}

#[test]
fn a_queued_message_can_be_taken_back_or_read_now() {
    if !in_own_home() {
        return;
    }
    let provider = Arc::new(Gated::default());
    let mut w = world(provider.clone());
    assert_eq!(w.chat.send(text("first")), Taken::All);
    assert_eq!(w.chat.send(text("drop me")), Taken::Words);
    assert_eq!(w.chat.send(text("now")), Taken::Words);
    let mut seen = Vec::new();
    while let Ok(update) = w.updates.try_recv() {
        seen.push(update);
    }
    let waiting = queue_of(&seen).expect("a queue update");
    assert_eq!(waiting.len(), 2);
    assert!(w.chat.unqueue(waiting[0].id));
    assert!(!w.chat.unqueue(waiting[0].id), "already gone");
    // Said to the run now: in the transcript at once, and out of the queue.
    assert!(w.chat.read_now(waiting[1].id));
    assert!(!w.chat.read_now(waiting[1].id), "said once");
    assert!(w.chat.items().contains(&Item::User("now".to_owned())));
    provider
        .open
        .store(true, std::sync::atomic::Ordering::SeqCst);
    finished(&mut w.updates);
    // Nothing was left to send when the turn ended, so no second turn starts.
    std::thread::sleep(Duration::from_millis(300));
    assert!(!w.chat.is_running());
    let items = w.chat.items();
    assert!(!items.contains(&Item::User("drop me".to_owned())));
    // The agent read it in the turn that was going, in the same request that followed it.
    assert!(
        provider
            .seen
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.contains("now"))
    );
}

#[test]
fn a_stopped_run_says_so_and_stays_stopped() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat.send(text("hi"));
    w.chat.cancel();
    finished(&mut w.updates);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        w.chat.items().last(),
        Some(&Item::Notice("Stopped.".to_owned()))
    );
    assert!(!w.chat.is_running());
}

/// Refuses once for asking too often, then answers.
#[derive(Debug, Default)]
struct BusyOnce(std::sync::atomic::AtomicU32);

#[async_trait::async_trait]
impl vivianne_providers::Provider for BusyOnce {
    fn id(&self) -> &'static str {
        "demo"
    }

    async fn stream(
        &self,
        request: &vivianne_providers::ChatRequest,
    ) -> Result<vivianne_providers::EventStream, vivianne_providers::ProviderError> {
        // The thread's name is asked for beside the run, without tools: only the run's own call is refused.
        if !request.tools.is_empty()
            && self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0
        {
            return Err(vivianne_providers::ProviderError::Failed(
                "429 Too Many Requests: rate limit exceeded".into(),
            ));
        }
        let events = [
            Ok(vivianne_providers::ChatEvent::Text("There now.".into())),
            Ok(vivianne_providers::ChatEvent::Done),
        ];
        Ok(Box::pin(futures::stream::iter(events)))
    }
}

#[test]
fn a_wait_to_try_the_model_again_is_told_and_then_taken_back() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(BusyOnce::default()));
    w.chat.send(text("hello"));
    let told: Vec<Option<(u32, u32)>> = finished(&mut w.updates)
        .into_iter()
        .filter_map(|update| match update {
            ChatUpdate::Retry(retry) => Some(retry),
            _ => None,
        })
        .collect();
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(matches!(told[0], Some((1, of)) if of > 1), "{told:?}");
    assert_eq!(told[1], None);
}
