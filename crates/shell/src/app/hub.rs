//! How one thread reaches another: the tools `message_thread`, `ask_thread` and `spawn_thread` run on the agent's
//! side, but the threads are views only the window can touch. A tool puts a command in the [`Bridge`], the window's
//! request loop carries it out on the UI thread, and the answer comes back over a channel. A reply is noticed when a
//! thread that was running stops.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use gpui_kit::{Context, Window};
use tokio::sync::oneshot;
use vivianne_runtime::orchestration::{Delivered, Held, NewThread, ThreadHub};

use super::AppView;

/// How long a tool waits for the window to carry a command out. The loop ticks twice a second, and opening a saved
/// thread to deliver to it takes a few ticks more.
const WINDOW_SECS: u64 = 15;
/// How many ticks a message waits for the thread it is for to finish opening.
const OPEN_TRIES: u16 = 20;
/// How many ticks a message waits for a busy thread to finish (half an hour); after that it is dropped.
const HOLD_TICKS: u16 = 3600;
const TITLE_CHARS: usize = 48;

pub enum Command {
    Deliver {
        to: String,
        text: String,
        /// Ticks spent waiting, for the thread to open or to finish what it is doing.
        tries: u16,
        /// Answered once, as soon as it is known whether the thread was idle or busy.
        reply: Option<oneshot::Sender<Result<Delivered, String>>>,
        /// Told how many replies the thread had finished at the moment the message was actually given to it.
        sent: Option<oneshot::Sender<u64>>,
    },
    Spawn {
        title: Option<String>,
        prompt: String,
        held: Held,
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
    waiting: AtomicUsize,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Bridge {
    pub(super) fn send(&self, command: Command) {
        locked(&self.commands).push(command);
    }

    pub fn take(&self) -> Vec<Command> {
        std::mem::take(&mut *locked(&self.commands))
    }

    /// Whether the window has anything to do for the threads.
    pub fn busy(&self) -> bool {
        !locked(&self.commands).is_empty() || self.waiting.load(Ordering::Relaxed) > 0
    }

    /// Called by the window each tick with the threads it has open and whether each is working.
    pub fn observe(&self, threads: impl Iterator<Item = (String, bool, String)>) {
        let (mut running, mut replies) = (locked(&self.running), locked(&self.replies));
        for (id, working, last) in threads {
            if working {
                running.insert(id);
            } else if running.remove(&id) && self.waiting.load(Ordering::Relaxed) > 0 {
                let slot = replies.entry(id).or_default();
                slot.0 += 1;
                slot.1 = last;
            }
        }
    }

    /// Whether `id` was working at the last look: the one moment its reply is worth reading.
    fn was_running(&self, id: &str) -> bool {
        locked(&self.running).contains(id)
    }

    pub(super) fn finished(&self, id: &str) -> u64 {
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
            reply: Some(reply),
            sent: None,
        })
        .await
    }

    async fn ask(&self, to: &str, text: String, wait: Duration) -> Result<String, String> {
        struct Waiting<'a>(&'a Bridge);
        impl Drop for Waiting<'_> {
            fn drop(&mut self) {
                self.0.waiting.fetch_sub(1, Ordering::Relaxed);
            }
        }
        self.0.waiting.fetch_add(1, Ordering::Relaxed);
        let _waiting = Waiting(&self.0);
        let deadline = Instant::now() + wait;
        let (sent, sent_at) = oneshot::channel();
        self.through_window(|reply| Command::Deliver {
            to: to.to_owned(),
            text,
            tries: 0,
            reply: Some(reply),
            sent: Some(sent),
        })
        .await?;
        // A busy thread is given the question when it is idle: its current turn is not the answer.
        let before = tokio::time::timeout_at(deadline.into(), sent_at)
            .await
            .map_err(|_| "it was still busy and has not been given the question yet.".to_owned())?
            .map_err(|_| "the question was dropped before it was given.".to_owned())?;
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
        held: Held,
    ) -> Result<NewThread, String> {
        if agent.is_some() {
            return Err("starting a thread on a coding agent is not available yet: leave `agent` out to use Vivianne's own agent.".to_owned());
        }
        self.through_window(|reply| Command::Spawn {
            title,
            prompt,
            held,
            reply,
        })
        .await
    }
}

/// What to do with a message for a thread, given whether it is open and working, and how long it has waited.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// Not open yet.
    Open,
    GiveUp,
    /// Open and working.
    Hold,
    /// Held for too long: the thread at this index is told.
    Drop(usize),
    /// Idle: give it the message. The index of the thread.
    Give(usize),
}

/// `state` is the open thread's index and whether it is working, or `None` when it is not open.
fn plan(state: Option<(usize, bool)>, tries: u16) -> Step {
    match state {
        None if tries >= OPEN_TRIES => Step::GiveUp,
        None => Step::Open,
        Some((index, true)) if tries >= HOLD_TICKS => Step::Drop(index),
        Some((_, true)) => Step::Hold,
        Some((index, false)) => Step::Give(index),
    }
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
                    sent,
                } => self.deliver_to(to, text, tries, (reply, sent), window, cx),
                Command::Spawn {
                    title,
                    prompt,
                    held,
                    reply,
                } => {
                    let _ = reply.send(self.start_thread(title, &prompt, held, window, cx));
                }
            }
        }
        let seen: Vec<_> = self
            .threads
            .iter()
            .filter_map(|t| {
                let chat = t.chat.read(cx);
                let id = chat.thread_id()?.to_owned();
                let working = chat.is_running();
                // The reply is read only when the thread has just stopped, not for every thread every tick.
                let last = if !working && bridge().was_running(&id) { chat.last_reply().unwrap_or_default() } else { String::new() };
                Some((id, working, last))
            })
            .collect();
        bridge().observe(seen.into_iter());
    }

    fn deliver_to(
        &mut self,
        to: String,
        text: String,
        tries: u16,
        (mut reply, sent): (
            Option<oneshot::Sender<Result<Delivered, String>>>,
            Option<oneshot::Sender<u64>>,
        ),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self
            .threads
            .iter()
            .position(|t| t.chat.read(cx).thread_id() == Some(to.as_str()));
        let state = open.map(|index| (index, self.threads[index].chat.read(cx).is_running()));
        let again = |reply, sent, tries| Command::Deliver {
            to: to.clone(),
            text: text.clone(),
            tries,
            reply,
            sent,
        };
        match plan(state, tries) {
            Step::Open => {
                // A saved thread that is not open yet opens in the background; try again on the next tick.
                if tries == 0 {
                    self.open_saved(&to, window, cx);
                }
                bridge().send(again(reply, sent, tries + 1));
            }
            Step::GiveUp => {
                if let Some(reply) = reply {
                    let _ = reply.send(Err(format!("no conversation {to} could be opened.")));
                }
            }
            Step::Hold => {
                // Busy: it is given this when it is idle, never steered into what it is doing.
                if let Some(reply) = reply.take() {
                    let _ = reply.send(Ok(Delivered::Queued));
                }
                bridge().send(again(None, sent, tries + 1));
            }
            Step::Drop(index) => {
                let chat = self.threads[index].chat.clone();
                chat.update(cx, |chat, cx| {
                    chat.note("A message from another conversation was dropped: this thread stayed busy for half an hour.", cx);
                });
            }
            Step::Give(index) => {
                let chat = self.threads[index].chat.clone();
                if let Some(sent) = sent {
                    let _ = sent.send(bridge().finished(&to));
                }
                chat.update(cx, |chat, cx| chat.ask(&text, window, cx));
                if let Some(reply) = reply {
                    let _ = reply.send(Ok(Delivered::Woke));
                }
            }
        }
    }

    fn start_thread(
        &mut self,
        title: Option<String>,
        prompt: &str,
        held: Held,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<NewThread, String> {
        let index = self.add_thread(window, cx);
        let chat = self.threads[index].chat.clone();
        // A thread a thread starts is held to the one that started it, before it is given anything to do.
        let title = title.unwrap_or_else(|| vivianne_runtime::session_stats::preview(prompt, TITLE_CHARS));
        chat.update(cx, |chat, cx| {
            chat.hold_to(held.mode == vivianne_core::Mode::Plan, held.sandbox, cx);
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
                    if let Command::Deliver { reply, sent, .. } = command {
                        let _ = reply.expect("asked").send(Ok(Delivered::Woke));
                        let _ = sent.expect("ask wants it").send(window.finished("t"));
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
                    if let Command::Deliver { reply, sent, .. } = command {
                        let _ = reply.expect("asked").send(Ok(Delivered::Queued));
                        let _ = sent.expect("ask wants it").send(0);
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
    async fn a_question_to_a_busy_thread_is_answered_by_the_turn_it_starts_not_the_one_running() {
        let bridge = Arc::new(Bridge::default());
        let hub = AppHub(bridge.clone());
        let window = bridge.clone();
        // The thread is mid-turn. The window says so, holds the question, and gives it once the turn is over.
        window.observe([("t".to_owned(), true, String::new())].into_iter());
        let ui = tokio::spawn(async move {
            let command = loop {
                if let Some(command) = window.take().pop() {
                    break command;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            };
            let Command::Deliver { reply, sent, .. } = command else {
                panic!("a question was expected");
            };
            let _ = reply.expect("asked").send(Ok(Delivered::Queued));
            tokio::time::sleep(Duration::from_millis(80)).await;
            window.observe([("t".to_owned(), false, "old".to_owned())].into_iter());
            let _ = sent.expect("ask wants it").send(window.finished("t"));
            window.observe([("t".to_owned(), true, String::new())].into_iter());
            tokio::time::sleep(Duration::from_millis(80)).await;
            window.observe([("t".to_owned(), false, "new".to_owned())].into_iter());
        });
        let said = hub
            .ask("t", "question".to_owned(), Duration::from_secs(5))
            .await;
        ui.await.expect("window ran");
        assert_eq!(said, Ok("new".to_owned()));
    }

    #[test]
    fn a_busy_thread_is_waited_for_never_steered_and_an_unopened_one_is_given_time() {
        assert_eq!(plan(Some((3, false)), 0), Step::Give(3));
        assert_eq!(plan(Some((3, true)), 0), Step::Hold);
        assert_eq!(plan(Some((3, true)), HOLD_TICKS), Step::Drop(3));
        assert_eq!(plan(None, 0), Step::Open);
        assert_eq!(plan(None, OPEN_TRIES), Step::GiveUp);
    }

    #[tokio::test]
    async fn a_coding_agent_thread_is_refused_instead_of_started_on_the_wrong_agent() {
        let hub = AppHub(Arc::default());
        let held = Held {
            mode: vivianne_core::Mode::Ask,
            sandbox: vivianne_tools::confinement::SandboxMode::WorkspaceWrite,
        };
        let said = hub
            .spawn(None, "do it".to_owned(), Some("claude".to_owned()), held)
            .await;
        assert!(said.is_err_and(|why| why.contains("not available yet")));
    }
}
