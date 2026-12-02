//! How one thread reaches another: the tools `message_thread`, `ask_thread` and `spawn_thread` run on the agent's
//! side, but the threads are views only the window can touch. A tool puts a command in the [`Bridge`], the window's
//! request loop carries it out on the UI thread, and the answer comes back over a channel. A reply is noticed when a
//! thread that was running stops.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use gpui_kit::{Context, Window};
use tokio::sync::oneshot;
use vivianne_runtime::orchestration::{Delivered, NewThread, ThreadHub};

use super::AppView;

/// How long a tool waits for the window to carry a command out. The loop ticks twice a second, and opening a saved
/// thread to deliver to it takes a few ticks more.
const WINDOW_SECS: u64 = 15;
/// How many ticks a message waits for the thread it is for to finish opening.
const OPEN_TRIES: u8 = 20;
const TITLE_CHARS: usize = 48;

pub enum Command {
    Deliver {
        to: String,
        text: String,
        tries: u8,
        reply: oneshot::Sender<Result<Delivered, String>>,
    },
    Spawn {
        title: Option<String>,
        prompt: String,
        reply: oneshot::Sender<Result<NewThread, String>>,
    },
}

/// What passes between the agent's side and the window.
#[derive(Default)]
pub struct Bridge {
    commands: Mutex<Vec<Command>>,
    /// Threads seen working, so that when one stops its reply can be taken.
    running: Mutex<HashSet<String>>,
    /// For each thread: how many replies it has finished, and the last.
    replies: Mutex<HashMap<String, (u64, String)>>,
    /// How many `ask_thread` calls are waiting, so the window knows to keep watching.
    waiting: Mutex<usize>,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Bridge {
    fn send(&self, command: Command) {
        locked(&self.commands).push(command);
    }

    pub fn take(&self) -> Vec<Command> {
        std::mem::take(&mut *locked(&self.commands))
    }

    /// Whether the window has anything to do for the threads.
    pub fn busy(&self) -> bool {
        !locked(&self.commands).is_empty() || *locked(&self.waiting) > 0
    }

    /// Called by the window each tick with the threads it has open and whether each is working.
    pub fn observe(&self, threads: impl Iterator<Item = (String, bool, String)>) {
        let (mut running, mut replies) = (locked(&self.running), locked(&self.replies));
        for (id, working, last) in threads {
            if working {
                running.insert(id);
            } else if running.remove(&id) {
                let slot = replies.entry(id).or_default();
                slot.0 += 1;
                slot.1 = last;
            }
        }
    }

    fn finished(&self, id: &str) -> u64 {
        locked(&self.replies).get(id).map_or(0, |(count, _)| *count)
    }

    fn reply_after(&self, id: &str, before: u64) -> Option<String> {
        locked(&self.replies)
            .get(id)
            .filter(|(count, _)| *count > before)
            .map(|(_, text)| text.clone())
    }
}

/// The hub the tools use.
pub struct AppHub(pub Arc<Bridge>);

#[must_use]
pub fn bridge() -> &'static Arc<Bridge> {
    static BRIDGE: OnceLock<Arc<Bridge>> = OnceLock::new();
    BRIDGE.get_or_init(Arc::default)
}

impl AppHub {
    async fn through_window<T>(
        &self,
        make: impl FnOnce(oneshot::Sender<Result<T, String>>) -> Command,
    ) -> Result<T, String> {
        let (reply, answer) = oneshot::channel();
        self.0.send(make(reply));
        match tokio::time::timeout(Duration::from_secs(WINDOW_SECS), answer).await {
            Ok(Ok(result)) => result,
            _ => Err("the app did not answer in time; is its window open?".to_owned()),
        }
    }
}

#[async_trait]
impl ThreadHub for AppHub {
    async fn deliver(&self, to: &str, text: String) -> Result<Delivered, String> {
        self.through_window(|reply| Command::Deliver {
            to: to.to_owned(),
            text,
            tries: 0,
            reply,
        })
        .await
    }

    async fn ask(&self, to: &str, text: String, wait: Duration) -> Result<String, String> {
        struct Waiting<'a>(&'a Bridge);
        impl Drop for Waiting<'_> {
            fn drop(&mut self) {
                *locked(&self.0.waiting) -= 1;
            }
        }
        *locked(&self.0.waiting) += 1;
        let _waiting = Waiting(&self.0);
        let before = self.0.finished(to);
        self.deliver(to, text).await?;
        let deadline = Instant::now() + wait;
        loop {
            if let Some(reply) = self.0.reply_after(to, before) {
                return Ok(if reply.trim().is_empty() {
                    "(it finished without writing a reply)".to_owned()
                } else {
                    reply
                });
            }
            if Instant::now() >= deadline {
                return Err("it did not finish in time; it may still be working. Read it with read_thread later.".to_owned());
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    async fn spawn(
        &self,
        title: Option<String>,
        prompt: String,
        agent: Option<String>,
    ) -> Result<NewThread, String> {
        if agent.is_some() {
            return Err("starting a thread on a coding agent is not available yet: leave `agent` out to use Vivianne's own agent.".to_owned());
        }
        self.through_window(|reply| Command::Spawn {
            title,
            prompt,
            reply,
        })
        .await
    }
}

fn short(text: &str) -> String {
    let line = text.lines().next().unwrap_or("").trim();
    line.chars().take(TITLE_CHARS).collect()
}

impl AppView {
    /// Carries out what the threads asked for, and notes which of them have stopped working.
    pub(super) fn run_hub(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for command in bridge().take() {
            match command {
                Command::Deliver {
                    to,
                    text,
                    tries,
                    reply,
                } => self.deliver_to(to, text, tries, reply, window, cx),
                Command::Spawn {
                    title,
                    prompt,
                    reply,
                } => {
                    let _ = reply.send(self.start_thread(title, &prompt, window, cx));
                }
            }
        }
        let seen: Vec<_> = self
            .threads
            .iter()
            .filter_map(|t| {
                let chat = t.chat.read(cx);
                Some((
                    chat.thread_id()?.to_owned(),
                    chat.is_running(),
                    chat.last_reply().unwrap_or_default(),
                ))
            })
            .collect();
        bridge().observe(seen.into_iter());
    }

    fn deliver_to(
        &mut self,
        to: String,
        text: String,
        tries: u8,
        reply: oneshot::Sender<Result<Delivered, String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self
            .threads
            .iter()
            .position(|t| t.chat.read(cx).thread_id() == Some(to.as_str()));
        let Some(index) = open else {
            if tries >= OPEN_TRIES {
                let _ = reply.send(Err(format!("no conversation {to} could be opened.")));
                return;
            }
            // A saved thread that is not open yet opens in the background; try again on the next tick.
            if tries == 0 {
                self.open_saved(&to, window, cx);
            }
            bridge().send(Command::Deliver {
                to,
                text,
                tries: tries + 1,
                reply,
            });
            return;
        };
        let chat = self.threads[index].chat.clone();
        let busy = chat.read(cx).is_running();
        chat.update(cx, |chat, cx| chat.ask(&text, window, cx));
        let _ = reply.send(Ok(if busy {
            Delivered::Queued
        } else {
            Delivered::Woke
        }));
    }

    fn start_thread(
        &mut self,
        title: Option<String>,
        prompt: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<NewThread, String> {
        let index = self.add_thread(window, cx);
        let chat = self.threads[index].chat.clone();
        let title = title.unwrap_or_else(|| short(prompt));
        chat.update(cx, |chat, cx| {
            chat.run_scheduled(&title, prompt, true, window, cx);
        });
        let id = chat.read(cx).thread_id().map(str::to_owned);
        cx.notify();
        id.map(|id| NewThread { id, title })
            .ok_or_else(|| "the new conversation could not start (is a model set up?).".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_ask_returns_the_reply_of_the_turn_that_follows_it() {
        let bridge = Arc::new(Bridge::default());
        let hub = AppHub(bridge.clone());
        let window = bridge.clone();
        // A stand-in for the window: delivers, shows the thread working, then finished with a reply.
        let ui = tokio::spawn(async move {
            loop {
                for command in window.take() {
                    if let Command::Deliver { reply, .. } = command {
                        let _ = reply.send(Ok(Delivered::Woke));
                        window.observe([("t".to_owned(), true, String::new())].into_iter());
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        window.observe([("t".to_owned(), false, "done: 42".to_owned())].into_iter());
                        return;
                    }
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
        let said = hub
            .ask("t", "what is it?".to_owned(), Duration::from_secs(5))
            .await;
        ui.await.expect("window ran");
        assert_eq!(said, Ok("done: 42".to_owned()));
        assert!(!bridge.busy(), "nothing is left waiting");
    }

    #[tokio::test]
    async fn an_ask_that_nobody_answers_gives_up_and_stops_waiting() {
        let bridge = Arc::new(Bridge::default());
        let hub = AppHub(bridge.clone());
        let window = bridge.clone();
        let ui = tokio::spawn(async move {
            loop {
                for command in window.take() {
                    if let Command::Deliver { reply, .. } = command {
                        let _ = reply.send(Ok(Delivered::Queued));
                        return;
                    }
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
        let said = hub
            .ask("t", "hello?".to_owned(), Duration::from_millis(300))
            .await;
        ui.await.expect("window ran");
        assert!(said.is_err_and(|why| why.contains("did not finish")));
        assert!(!bridge.busy());
    }

    #[tokio::test]
    async fn a_coding_agent_thread_is_refused_instead_of_started_on_the_wrong_agent() {
        let hub = AppHub(Arc::default());
        let said = hub
            .spawn(None, "do it".to_owned(), Some("claude".to_owned()))
            .await;
        assert!(said.is_err_and(|why| why.contains("not available yet")));
    }
}
