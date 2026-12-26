//! How one thread reaches another: what the tools `message_thread`, `ask_thread` and `spawn_thread` do here.

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tokio::sync::oneshot;
use vivianne_core::{Mode, Thinking};
use vivianne_runtime::orchestration::{self, Delivered, Held, NewThread, ThreadHub};
use vivianne_runtime::session_stats;

use super::{App, AppUpdate};
use crate::chat::controller::{Chat, Message};

/// How often a message waiting for a busy thread tries again.
const LOOK: Duration = Duration::from_millis(250);
/// How long it waits before it is dropped.
const HOLD: Duration = Duration::from_secs(30 * 60);
const TITLE_CHARS: usize = 48;
const DROPPED: &str =
    "A message from another conversation was dropped: this thread stayed busy for half an hour.";

/// The app's threads as the tools reach them.
#[derive(Debug)]
pub struct Threads(Weak<App>);

/// Gives the thread the message once it is idle, never steered into what it is doing. The reply of the turn it starts.
async fn give(chat: &Arc<Chat>, text: &str, until: Instant) -> Option<oneshot::Receiver<String>> {
    loop {
        if let Some(reply) = chat.send_when_idle(Message::words(text, Thinking::default())) {
            return Some(reply);
        }
        if Instant::now() >= until {
            return None;
        }
        tokio::time::sleep(LOOK).await;
    }
}

impl App {
    /// Lets the agents' tools reach this app's threads. Once, at start.
    pub fn connect_agents(self: &Arc<Self>) {
        orchestration::set_hub(Arc::new(self.threads_for_agents()));
    }

    /// Gives a thread a message from a page, such as a review's findings: it is opened if need be, and a busy one
    /// gets it when it is idle.
    pub async fn hand_over(self: &Arc<Self>, thread: &str, text: String) -> Result<(), String> {
        self.threads_for_agents()
            .deliver(thread, text)
            .await
            .map(drop)
    }

    #[must_use]
    pub fn threads_for_agents(self: &Arc<Self>) -> Threads {
        Threads(Arc::downgrade(self))
    }
}

impl Threads {
    fn app(&self) -> Result<Arc<App>, String> {
        self.0
            .upgrade()
            .ok_or_else(|| "the app is closing.".to_owned())
    }

    fn reach(&self, to: &str) -> Result<Arc<Chat>, String> {
        let app = self.app()?;
        if let Some(chat) = app.thread(to) {
            return Ok(chat);
        }
        let chat = app
            .open_saved(to)
            .map_err(|why| format!("no conversation {to} could be opened: {why}"))?;
        app.tell(AppUpdate::Show(chat.thread_id()));
        Ok(chat)
    }
}

#[async_trait]
impl ThreadHub for Threads {
    async fn deliver(&self, to: &str, text: String) -> Result<Delivered, String> {
        let chat = self.reach(to)?;
        if chat
            .send_when_idle(Message::words(&text, Thinking::default()))
            .is_some()
        {
            return Ok(Delivered::Woke);
        }
        tokio::spawn(async move {
            if give(&chat, &text, Instant::now() + HOLD).await.is_none() {
                chat.note(DROPPED);
            }
        });
        Ok(Delivered::Queued)
    }

    async fn ask(&self, to: &str, text: String, wait: Duration) -> Result<String, String> {
        let chat = self.reach(to)?;
        let until = Instant::now() + wait;
        // A busy thread is given the question when it is idle: its current turn is not the answer.
        let reply = give(&chat, &text, until)
            .await
            .ok_or("it was still busy and has not been given the question yet.")?;
        match tokio::time::timeout_at(until.into(), reply).await {
            Ok(Ok(reply)) if reply.trim().is_empty() => Ok("(it finished without writing a reply)".to_owned()),
            Ok(Ok(reply)) => Ok(reply),
            Ok(Err(_)) => Err("the question was dropped before it was answered.".to_owned()),
            Err(_) => Err("it did not finish in time; it may still be working. Read it with read_thread later.".to_owned()),
        }
    }

    async fn spawn(
        &self,
        title: Option<String>,
        prompt: String,
        agent: Option<String>,
        held: Held,
    ) -> Result<NewThread, String> {
        if agent.is_some() {
            return Err("starting a thread on a coding agent is not available yet: leave `agent` out to use Vivianne's own agent.".to_owned());
        }
        let app = self.app()?;
        let chat = app
            .add(&app.workspace())
            .map_err(|why| format!("the new conversation could not start: {why}"))?;
        // A thread a thread starts is held to the one that started it, before it is given anything to do.
        chat.hold_to(held.mode == Mode::Plan, held.sandbox);
        let title = title.unwrap_or_else(|| session_stats::preview(&prompt, TITLE_CHARS));
        chat.run_scheduled(&title, &prompt, true, Thinking::default());
        app.tell(AppUpdate::Opened(chat.thread_id()));
        Ok(NewThread {
            id: chat.thread_id(),
            title,
        })
    }
}
