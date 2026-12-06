//! The numbers and names beside the message box: the branch, what the thread has used, the model's window.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures::stream;
use vivianne_host::chat::controller::{ChatUpdate, Figures};
use vivianne_host::chat::models::ModelChoice;
use vivianne_providers::{ChatEvent, ChatRequest, EventStream, Provider, ProviderError, Spent};

use crate::{World, finished, in_own_home, text, world};

/// Answers one word and says what it cost.
#[derive(Debug)]
struct Priced;

#[async_trait]
impl Provider for Priced {
    fn id(&self) -> &'static str {
        "demo"
    }

    async fn stream(&self, _: &ChatRequest) -> Result<EventStream, ProviderError> {
        let spent = Spent {
            provider: "demo".to_owned(),
            model: "demo".to_owned(),
            input: 12_000,
            output: 400,
            cost: Some(0.034),
            ..Spent::default()
        };
        let events = [
            ChatEvent::Text("Done.".to_owned()),
            ChatEvent::Usage(spent),
            ChatEvent::Done,
        ];
        Ok(Box::pin(stream::iter(events.map(Ok))))
    }
}

fn figures(w: &mut World, wanted: impl Fn(&Figures) -> bool) -> Figures {
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut last = None;
    loop {
        match w.updates.try_recv() {
            Ok(ChatUpdate::Figures(found)) if wanted(&found) => return found,
            Ok(ChatUpdate::Figures(found)) => last = Some(found),
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
        assert!(Instant::now() < deadline, "never: {last:?}");
    }
}

fn git(args: &[&str]) {
    let folder = PathBuf::from(std::env::var_os("VIV_HOME").unwrap()).join("project");
    let done = std::process::Command::new("git")
        .args(args)
        .current_dir(folder)
        .status()
        .unwrap();
    assert!(done.success(), "{args:?}");
}

#[test]
fn a_finished_reply_brings_the_branch_and_what_the_thread_has_used() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Priced));
    git(&["init", "-q", "-b", "trunk"]);
    w.chat.send(text("hi"));
    finished(&mut w.updates);
    let found = figures(&mut w, |f| f.branch.is_some() && f.usage.is_some());
    assert_eq!(found.branch.as_deref(), Some("trunk"));
    let usage = found.usage.unwrap();
    assert!(usage.starts_with("this thread: 12.0K in"), "{usage}");
    assert_eq!(found.plan, None);
}

#[test]
fn the_chosen_models_window_is_told() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Priced));
    let mut wide = ModelChoice::new("demo", "demo", "Demo");
    wide.context_window = Some(128_000);
    w.chat.set_models(vec![wide]);
    w.chat.refresh_figures();
    assert_eq!(figures(&mut w, |_| true).context_window, Some(128_000));
}
