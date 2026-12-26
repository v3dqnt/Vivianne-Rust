//! What starts without anyone typing: automations whose time has come or whose folder got a file, scheduled tasks
//! that are due, and tasks the person asked to run now.

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use vivianne_core::Thinking;
use vivianne_runtime::automation::{self, Fired};
use vivianne_runtime::schedule::store::{Due, Store};
use vivianne_runtime::schedule::{board, domain};

use super::{App, AppUpdate};

/// How often the tasks the person asked to run now are looked at.
const QUEUED: Duration = Duration::from_millis(500);
/// How often the clocks are.
const DUE: Duration = Duration::from_secs(30);

fn now() -> i64 {
    i64::try_from(automation::now_ms()).unwrap_or(i64::MAX)
}

impl App {
    /// Watches for what is due, for as long as the app is there.
    pub fn start_scheduler(self: &Arc<Self>) {
        let app: Weak<Self> = Arc::downgrade(self);
        self.runtime.spawn(async move {
            let mut looked: Option<Instant> = None;
            loop {
                let Some(app) = app.upgrade() else {
                    return;
                };
                let clocks = looked.is_none_or(|at| at.elapsed() >= DUE);
                if clocks {
                    looked = Some(Instant::now());
                }
                // The tasks are read off the async threads.
                let _ = tokio::task::spawn_blocking(move || {
                    if clocks {
                        app.run_due();
                    }
                    app.run_queued();
                })
                .await;
                tokio::time::sleep(QUEUED).await;
            }
        });
    }

    /// Starts every automation and scheduled task whose time has come.
    pub fn run_due(&self) {
        for fired in automation::due(automation::now_ms()) {
            self.run_automation(fired);
        }
        for due in Store::standard().due(now()).unwrap_or_default() {
            self.run_scheduled(due);
        }
    }

    /// Runs the tasks the person asked to run now. One stays queued while its conversation is busy.
    pub fn run_queued(&self) {
        let store = Store::standard();
        for id in board::queued() {
            match store.view(&id) {
                Ok(entry) => {
                    if self.run_scheduled(board::run_now(entry, now())) {
                        board::dequeue(&id);
                    }
                }
                // Deleted since it was asked for.
                Err(_) => board::dequeue(&id),
            }
        }
    }

    /// An automation fired: it runs in a thread of its own, so what the person is looking at stays.
    pub fn run_automation(&self, fired: Fired) {
        let automation = fired.automation;
        let prompt = match &fired.file {
            Some(file) => format!(
                "{}\n\nThe file that set this off: {file}",
                automation.prompt
            ),
            None => automation.prompt.clone(),
        };
        let chat = match self.add(&self.workspace()) {
            Ok(chat) => chat,
            Err(why) => {
                vivianne_core::debuglog::log("app", format!("an automation did not run: {why}"));
                return;
            }
        };
        vivianne_telemetry::track("automation.fired", serde_json::json!({}));
        chat.automated();
        chat.run_automation(
            &automation.name,
            &prompt,
            automation.steps,
            Thinking::default(),
        );
        self.tell(AppUpdate::Opened(chat.thread_id()));
    }

    /// A scheduled task is due: it is sent to the conversation it names, or to a new one, and only then marked as
    /// delivered. `false` if it was not sent, because that conversation is busy or no model is set up.
    pub fn run_scheduled(&self, due: Due) -> bool {
        let task = &due.entry.task;
        let named = match &task.target {
            domain::Target::Session { session_id } => Some(session_id.clone()),
            domain::Target::NewOnce { session_id, .. } if !session_id.is_empty() => {
                Some(session_id.clone())
            }
            _ => None,
        };
        let already = named.as_deref().and_then(|id| self.thread(id));
        let opened = already.is_none();
        let saved = named
            .as_deref()
            .is_some_and(vivianne_runtime::store::exists);
        // The conversation it named, or a new one when that is gone.
        let chat = match already {
            Some(chat) => Ok(chat),
            None => named
                .filter(|id| vivianne_runtime::store::exists(id))
                .map_or_else(|| self.add(&self.workspace()), |id| self.open_saved(&id)),
        };
        let chat = match chat {
            Ok(chat) => chat,
            Err(why) => {
                vivianne_core::debuglog::log("app", format!("a task did not run: {why}"));
                return false;
            }
        };
        if chat.is_running() {
            return false;
        }
        let message = domain::reminder(&task.id, &task.prompt, &domain::iso(due.occurrence_at));
        if chat.is_empty() {
            chat.automated();
        }
        chat.run_scheduled(&task.title, &message, chat.is_empty(), Thinking::default());
        // A task changed meanwhile keeps its new form; this delivery is simply not recorded.
        let _ = Store::standard().delivered(&due, &chat.thread_id(), now());
        if opened {
            // A saved conversation is opened in front of the person; a new one starts behind what they are looking at.
            let said = if saved {
                AppUpdate::Show
            } else {
                AppUpdate::Opened
            };
            self.tell(said(chat.thread_id()));
        }
        true
    }
}
