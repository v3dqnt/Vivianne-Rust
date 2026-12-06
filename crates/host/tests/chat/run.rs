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

#[test]
fn a_second_send_while_running_steers() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Demo));
    assert_eq!(w.chat.send(text("first")), Taken::All);
    // A run that is going takes the words only, and nothing when there are none.
    assert_eq!(w.chat.send(text("  ")), Taken::Nothing);
    assert_eq!(w.chat.send(text("second")), Taken::Words);
    let seen = finished(&mut w.updates);
    assert_eq!(
        seen.iter()
            .filter(|u| **u == ChatUpdate::Running(true))
            .count(),
        1
    );
    let items = w.chat.items();
    assert!(items.contains(&Item::User("first".to_owned())));
    assert!(items.contains(&Item::User("second".to_owned())));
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
