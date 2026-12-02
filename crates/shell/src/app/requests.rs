//! What other screens ask the app to do, and the loop that does it: Settings cannot reach the threads itself.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use gpui_kit::{Context, Window};
use vivianne_runtime::schedule::board;
use vivianne_runtime::schedule::store::{Entry, Store};

use super::{AppView, Page};

const TICK: Duration = Duration::from_millis(500);

/// A message to start a task by asking for it, for the person to finish.
const TASK_PROMPT: &str = "Schedule a task: ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    OpenThread(String),
    CreateTaskInChat,
}

static ASKED: Mutex<Vec<Ask>> = Mutex::new(Vec::new());

pub fn ask(what: Ask) {
    ASKED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(what);
}

fn take() -> Vec<Ask> {
    std::mem::take(&mut *ASKED.lock().unwrap_or_else(PoisonError::into_inner))
}

impl AppView {
    pub(super) fn start_requests(window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let (asked, queued) = (take(), board::queued());
                if asked.is_empty() && queued.is_empty() && !super::hub::bridge().busy() {
                    continue;
                }
                // The tasks are read off the UI thread.
                let read = cx.background_executor().spawn(async move {
                    let store = Store::standard();
                    queued
                        .into_iter()
                        .map(|id| (store.view(&id), id))
                        .collect::<Vec<_>>()
                });
                let queued = read.await;
                let done = this.update_in(cx, |app, window, cx| {
                    for what in asked {
                        app.do_asked(what, window, cx);
                    }
                    app.run_hub(window, cx);
                    for (entry, id) in queued {
                        match entry {
                            Ok(entry) => app.run_queued(entry, &id, window, cx),
                            // Deleted since it was asked for.
                            Err(_) => board::dequeue(&id),
                        }
                    }
                });
                if done.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn do_asked(&mut self, what: Ask, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            Ask::OpenThread(id) => self.open_saved(&id, window, cx),
            Ask::CreateTaskInChat => {
                self.new_thread(window, cx);
                if let Page::Thread(index) = self.page
                    && let Some(thread) = self.threads.get(index)
                {
                    thread
                        .chat
                        .clone()
                        .update(cx, |chat, cx| chat.draft_message(TASK_PROMPT, window, cx));
                }
            }
        }
        cx.notify();
    }

    /// A task the person asked to run now: it stays queued while its conversation is busy or still opening.
    fn run_queued(&mut self, entry: Entry, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let now = i64::try_from(vivianne_runtime::automation::now_ms()).unwrap_or(i64::MAX);
        if self.run_scheduled(board::run_now(entry, now), window, cx) {
            board::dequeue(id);
        }
    }
}
