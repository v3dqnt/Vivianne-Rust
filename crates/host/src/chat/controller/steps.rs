//! What starts a run besides the message box: an automation's steps, a task the app was closed in the middle of, and
//! a background job that ends while the thread is idle.

use std::sync::Arc;
use std::time::Duration;

use vivianne_core::Thinking;
use vivianne_runtime::Agent;
pub use vivianne_runtime::automation::Step;
use vivianne_runtime::title;

use super::{Chat, ChatUpdate, Message};
use crate::chat::items::Item;
use crate::chat::session::RESUME_PROMPT;

/// How often an idle thread with running jobs looks for one that ended.
const JOB_CHECK: Duration = Duration::from_secs(1);

const STEP_WAITS: &str =
    "The next step waits for your OK: it is in the message box. Send it to go on.";
const INTERRUPTED: &str = "This task was interrupted when the app closed. Send the message below to carry on, or ignore it.";

impl Chat {
    /// Starts an automation here: names the thread, sends its first prompt, and keeps its later steps to send as
    /// each reply ends.
    /// Marks the thread, before anything is said in it, as one an automation started.
    pub(crate) fn automated(&self) {
        let (folder, state) = (self.workspace(), self.lock());
        let model = &state.selection;
        crate::app::origins::automated(
            state.session.thread_id(),
            &folder,
            &model.provider,
            &model.model,
        );
    }

    pub fn run_automation(
        self: &Arc<Self>,
        name: &str,
        prompt: &str,
        steps: Vec<Step>,
        thinking: Thinking,
    ) {
        self.rename(name);
        self.lock().steps = steps.into();
        self.send(Message::words(prompt, thinking));
    }

    /// Sends a scheduled task's message here; a conversation it just made takes the task's name.
    pub fn run_scheduled(
        self: &Arc<Self>,
        name: &str,
        message: &str,
        new: bool,
        thinking: Thinking,
    ) {
        if new {
            self.rename(name);
        }
        self.send(Message::words(message, thinking));
    }

    /// A name the person gave, which no model's better one replaces.
    pub fn rename(&self, name: &str) {
        let mut state = self.lock();
        state.title = Some((name.to_owned(), title::USER));
        self.tell(ChatUpdate::Title(name.to_owned()));
    }

    /// Offers to take up a task the app was closed in the middle of: says so, and puts the message that resumes it in
    /// the box for the person to send.
    pub fn offer_resume(&self) {
        let mut state = self.lock();
        self.push(&mut state, Item::Notice(INTERRUPTED.to_owned()));
        self.tell(ChatUpdate::Draft(RESUME_PROMPT.to_owned()));
    }

    /// The next step of an automation, when the reply it waited for is done. A step that asks first is put in the
    /// box for the person to send instead.
    pub(super) fn next_step(self: &Arc<Self>) {
        let (step, thinking) = {
            let mut state = self.lock();
            if state.running {
                return;
            }
            let Some(step) = state.steps.pop_front() else {
                return;
            };
            if step.ask_first {
                self.push(&mut state, Item::Notice(STEP_WAITS.to_owned()));
                self.tell(ChatUpdate::Draft(step.prompt));
                return;
            }
            (step, state.thinking)
        };
        self.send(Message::words(&step.prompt, thinking));
    }

    /// Our own agent, whose jobs and subagents a side panel shows. `None` for a coding agent.
    #[must_use]
    pub fn agent(&self) -> Option<Arc<Agent>> {
        self.lock().session.agent()
    }

    /// While the thread is idle and has background jobs, wakes the agent when one ends. A run that starts meanwhile
    /// takes the notices itself, and watches again when it ends.
    pub fn watch_jobs(self: &Arc<Self>) {
        let (agent, running) = {
            let state = self.lock();
            (state.session.agent(), state.running)
        };
        let Some(agent) = agent else {
            return;
        };
        if running || !(agent.background_running() || agent.has_steering()) {
            return;
        }
        let chat = self.clone();
        self.runtime.spawn(async move {
            // Two quiet looks before giving up: a job settles an instant before its notice arrives.
            let mut quiet = 0;
            while quiet < 2 {
                tokio::time::sleep(JOB_CHECK).await;
                if agent.has_steering() {
                    chat.wake(&agent);
                    return;
                }
                quiet = if agent.background_running() {
                    0
                } else {
                    quiet + 1
                };
                if chat.is_running() {
                    return;
                }
            }
        });
    }

    /// Starts a run with what the jobs had to say. The message box is left alone.
    fn wake(self: &Arc<Self>, agent: &Arc<Agent>) {
        let mut state = self.lock();
        if state.running {
            return;
        }
        let Some(text) = agent.take_waiting() else {
            return;
        };
        let thinking = state.thinking;
        let Some(run) = state.session.send(text.clone(), thinking) else {
            // Another Vivianne is writing this conversation: the notice waits for the next message.
            agent.steer(text);
            return;
        };
        self.push(&mut state, Item::Notice(text));
        self.start(state, run);
    }
}
