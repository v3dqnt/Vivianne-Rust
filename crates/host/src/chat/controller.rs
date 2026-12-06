//! One conversation as an interface drives it: send, steer, stop, answer, and a stream of what changed. It owns the
//! transcript, so an interface only draws it.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::runtime::Runtime;
use tokio::sync::mpsc::UnboundedSender;
use vivianne_core::{Mode, Thinking};
use vivianne_providers::env::Selection;
use vivianne_runtime::AgentEvent;
use vivianne_runtime::changes::ChangesSummary;
use vivianne_runtime::checkpoints::LastRun;
use vivianne_runtime::store::SavedThread;
use vivianne_runtime::title;

use super::attachments::{AttachedFile, compose_message, display_message};
use super::items::{self, Change, Item, NoticeKind};
use super::models::ModelChoice;
use super::session::{Finished, Run, Session as ChatSession};
use crate::notify::Note;

/// Agent events that arrive faster than this are applied together, so a fast stream reaches the interface a few
/// dozen times a second rather than once per token.
const BATCH: Duration = Duration::from_millis(40);

mod agent_models;
mod alerts;
mod commands;
mod controls;
mod figures;
mod models;
mod others;
mod signin;
mod steps;
mod undo;
mod work;
pub use signin::SignIn;

pub use agent_models::{AgentModelChoice, AgentModels, agent_menu};
pub use commands::{Asked, Suggestion};
pub use controls::{Choice, Choices, Controls, choices, choices_here, needs_risk_ok};
pub use figures::Figures;
pub use steps::Step;
pub use undo::turn_to_cut;

const CANNOT_STEER: &str =
    "This coding agent cannot be steered while it works; send it again when it has finished.";

/// How much of a sent message the thread took. The rest stays in the message box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Taken {
    /// A run started with the words, the quotes and the files.
    All,
    /// A run that is going was told the words. Quotes and files wait for the next message.
    Words,
    /// Nothing started: there was nothing to say, or it was refused.
    Nothing,
}

/// What changed, in the order it changed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ChatUpdate {
    /// The whole transcript, replaced.
    Reset(Vec<Item>),
    Appended(Item),
    Updated {
        index: usize,
        item: Item,
    },
    Running(bool),
    /// The model did not answer and is being asked again: which try, of how many. `None` once it is heard from.
    Retry(Option<(u32, u32)>),
    Title(String),
    /// What the newest run changed, per file, and whether it can be undone.
    Changes {
        undoable: bool,
        summary: Option<ChangesSummary>,
    },
    /// The person clicked a notification: bring the window forward.
    Front,
    /// Something to say on the desktop.
    Notify(Note),
    /// Words for the clipboard.
    Copy(String),
    /// Words for the message box, for the person to send or change.
    Draft(String),
    /// What the thread is set to.
    Controls(Controls),
    /// The numbers and names beside the message box.
    Figures(Figures),
    /// Which model answers from the next message on.
    Model {
        provider: String,
        model: String,
    },
    /// A coding agent has to be signed in with its command.
    SignIn(SignIn),
}

/// What the person sends.
#[derive(Debug, Clone)]
pub struct Message {
    pub text: String,
    /// Passages quoted from earlier in the conversation.
    pub quotes: Vec<String>,
    pub attachments: Vec<PathBuf>,
    pub thinking: Thinking,
}

impl Message {
    /// A message that is only its words.
    #[must_use]
    pub fn words(text: &str, thinking: Thinking) -> Self {
        Self {
            text: text.to_owned(),
            quotes: Vec::new(),
            attachments: Vec::new(),
            thinking,
        }
    }
}

struct State {
    session: ChatSession,
    items: Vec<Item>,
    running: bool,
    /// The thread's name and who gave it.
    title: Option<(String, &'static str)>,
    mode: Mode,
    /// The approval mode that approving a plan goes back to.
    before_plan: Mode,
    /// The provider and model the next message goes to.
    selection: Selection,
    /// Every model the saved keys reach; empty until they are looked up.
    models: Vec<ModelChoice>,
    /// What `@` searches, and the thread it was made for.
    completer: Option<(String, Arc<vivianne_runtime::mentions::Completer>)>,
    /// What an automation still has to say after the reply it is waiting for, one step at a time.
    steps: VecDeque<Step>,
    /// The thinking level of the last message sent, which runs nobody typed go on with.
    thinking: Thinking,
    /// What the newest run changed, from the checkpoints around it.
    changes: Option<LastRun>,
    /// The same run as the recorder saw it, per file.
    summary: Option<ChangesSummary>,
    /// An undo is under way.
    undoing: bool,
    /// The window is in front.
    focused: bool,
    /// Counts runs, so the follower of a stopped one leaves the chat alone.
    run: u64,
    /// Who waits to hear what the turn under way answers.
    waiting: Vec<tokio::sync::oneshot::Sender<String>>,
}

pub struct Chat {
    state: Mutex<State>,
    runtime: Arc<Runtime>,
    workspace: PathBuf,
    updates: UnboundedSender<ChatUpdate>,
}

impl std::fmt::Debug for Chat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chat")
            .field("workspace", &self.workspace)
            .finish_non_exhaustive()
    }
}

impl Chat {
    #[must_use]
    pub fn new(
        session: ChatSession,
        selection: Selection,
        workspace: PathBuf,
        updates: UnboundedSender<ChatUpdate>,
    ) -> Arc<Self> {
        let runtime = session.runtime();
        Arc::new(Self {
            state: Mutex::new(State {
                session,
                items: Vec::new(),
                running: false,
                title: None,
                mode: Mode::default(),
                before_plan: Mode::Ask,
                selection,
                models: Vec::new(),
                completer: None,
                steps: VecDeque::new(),
                thinking: Thinking::default(),
                changes: None,
                summary: None,
                undoing: false,
                focused: true,
                run: 0,
                waiting: Vec::new(),
            }),
            runtime,
            workspace,
            updates,
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Nobody listening is fine: the conversation carries on and is saved.
    fn tell(&self, update: ChatUpdate) {
        let _ = self.updates.send(update);
    }

    fn push(&self, state: &mut State, item: Item) {
        state.items.push(item.clone());
        self.tell(ChatUpdate::Appended(item));
    }

    #[must_use]
    pub fn items(&self) -> Vec<Item> {
        self.lock().items.clone()
    }

    #[must_use]
    pub fn is_running(&self) -> bool {
        self.lock().running
    }

    #[must_use]
    pub fn thread_id(&self) -> String {
        self.lock().session.thread_id().to_owned()
    }

    /// Sends a message. While a run works, its text steers that run instead.
    pub fn send(self: &Arc<Self>, message: Message) -> Taken {
        let mut state = self.lock();
        if state.running {
            let text = message.text.trim();
            if text.is_empty() {
                return Taken::Nothing;
            }
            let (item, taken) = if state.session.steer(text) {
                (Item::User(text.to_owned()), Taken::Words)
            } else {
                (Item::Notice(CANNOT_STEER.to_owned()), Taken::Nothing)
            };
            self.push(&mut state, item);
            return taken;
        }
        let Some(run) = self.prepare(&mut state, &message) else {
            return Taken::Nothing;
        };
        self.start(state, run);
        Taken::All
    }

    /// Starts a turn with a message and puts it in the transcript. `None` if nothing started.
    fn prepare(self: &Arc<Self>, state: &mut State, message: &Message) -> Option<Run> {
        let files: Vec<AttachedFile> = message
            .attachments
            .iter()
            .filter_map(|p| AttachedFile::from_path(p))
            .collect();
        if message.text.trim().is_empty() && files.is_empty() {
            return None;
        }
        let quoted: String = message
            .quotes
            .iter()
            .map(|q| vivianne_runtime::quotes::quote(q))
            .collect();
        let typed = vivianne_tools::skill_tool::expand_slash(&message.text, &self.workspace)
            .unwrap_or_else(|| message.text.clone());
        let sent = format!("{quoted}{}", compose_message(&typed, &files));
        state.thinking = message.thinking;
        let Some(run) = state.session.send(sent, message.thinking) else {
            if let Some(why) = state.session.take_refusal() {
                self.push(state, Item::Alert(NoticeKind::Warning, why));
            }
            return None;
        };
        if state.title.is_none() {
            self.name_thread(state, &message.text);
        }
        let shown = format!("{quoted}{}", display_message(&message.text, &files));
        self.push(state, Item::User(shown));
        Some(run)
    }

    /// Follows a run the session has started.
    fn start(self: &Arc<Self>, mut state: MutexGuard<'_, State>, run: Run) {
        state.running = true;
        crate::tuning::run_started();
        state.run += 1;
        self.tell(ChatUpdate::Running(true));
        let (chat, number) = (self.clone(), state.run);
        drop(state);
        self.runtime.spawn(chat.follow(run, number));
    }

    /// Names a new thread from its first ask at once, then asks the model for better.
    fn name_thread(self: &Arc<Self>, state: &mut State, first_ask: &str) {
        let fallback = title::fallback_title(first_ask);
        state.title = Some((fallback.clone(), title::AUTO));
        self.tell(ChatUpdate::Title(fallback));
        let Some(agent) = state.session.agent() else {
            return;
        };
        let (chat, text) = (self.clone(), first_ask.to_owned());
        self.runtime.spawn(async move {
            let Some(better) = agent.title(&text).await else {
                return;
            };
            let mut state = chat.lock();
            // A name the person gave while the model was thinking wins.
            if state
                .title
                .as_ref()
                .is_none_or(|(_, by)| *by != title::USER)
            {
                state.title = Some((better.clone(), title::AUTO));
                chat.tell(ChatUpdate::Title(better));
            }
        });
    }

    async fn follow(self: Arc<Self>, run: Run, number: u64) {
        let Run { mut events, done } = run;
        let mut recorded = vivianne_ai::inference::usage_store::version();
        let mut waiting = None;
        while let Some(first) = events.recv().await {
            let mut batch = vec![first];
            while let Ok(more) = events.try_recv() {
                batch.push(more);
            }
            {
                let mut state = self.lock();
                if state.run != number {
                    return;
                }
                for event in &batch {
                    let retry = match event {
                        AgentEvent::Retrying {
                            attempt,
                            max_attempts,
                            ..
                        } => Some((*attempt, *max_attempts)),
                        _ => None,
                    };
                    if retry != waiting {
                        waiting = retry;
                        self.tell(ChatUpdate::Retry(retry));
                    }
                    if let AgentEvent::Approval { id, title } = event {
                        self.ask_outside(&state, id, title);
                    }
                    match items::apply(&mut state.items, event) {
                        Change::Nothing => {}
                        Change::Appended => {
                            if let Some(item) = state.items.last() {
                                self.tell(ChatUpdate::Appended(item.clone()));
                            }
                        }
                        Change::Updated(index) => {
                            let item = state.items[index].clone();
                            self.tell(ChatUpdate::Updated { index, item });
                        }
                    }
                }
            }
            // Each model call, a subagent's too, is on record as it ends.
            let now = vivianne_ai::inference::usage_store::version();
            if now != recorded {
                recorded = now;
                self.refresh_figures();
            }
            tokio::time::sleep(BATCH).await;
        }
        // No answer means the run's task died; the chat must not stay working for ever.
        let finished: Option<Finished> = done.await.ok();
        let mut state = self.lock();
        if state.run != number {
            return;
        }
        let error = match finished {
            Some(finished) => state.session.finish(finished),
            None => Some(state.session.lost()),
        };
        if let Some(error) = error {
            self.offer_sign_in(&state, &error);
            self.push(&mut state, Item::Alert(NoticeKind::Error, error));
            // A workflow does not go on after a step that failed.
            state.steps.clear();
        }
        // Saved before the end is said, so whoever hears it finds the thread on disk.
        self.save(&state);
        state.running = false;
        crate::tuning::run_ended();
        self.tell(ChatUpdate::Running(false));
        Self::release(&mut state);
        drop(state);
        self.say_outside();
        self.refresh_changes();
        // The agent may have changed branch.
        self.refresh_figures();
        self.next_step();
        self.watch_jobs();
    }

    /// Stops the run in progress.
    pub fn cancel(&self) {
        let mut state = self.lock();
        if !state.running {
            return;
        }
        state.session.cancel();
        state.steps.clear();
        state.run += 1;
        state.running = false;
        crate::tuning::run_ended();
        self.push(&mut state, Item::Notice("Stopped.".to_owned()));
        self.tell(ChatUpdate::Running(false));
        Self::release(&mut state);
    }

    /// The person's answer to a request that waits. `false` if it no longer does.
    pub fn answer(&self, id: &str, allow: bool) -> bool {
        // Answered here, so a notification asking the same thing is taken down.
        crate::notify::withdraw(id);
        let mut state = self.lock();
        let waiting = state.session.answer(id, allow);
        if let Some(index) = items::answer_approval(&mut state.items, id, allow) {
            let item = state.items[index].clone();
            self.tell(ChatUpdate::Updated { index, item });
        }
        waiting
    }

    /// Fills the chat from a saved thread: what was said, its name and its mode.
    pub fn restore(self: &Arc<Self>, saved: SavedThread) {
        let mut state = self.lock();
        if state.running {
            return;
        }
        state.items = items::from_history(&saved.history);
        state.session.restore(saved.id, saved.history);
        state.session.set_mode(saved.mode);
        state.mode = saved.mode;
        let stored = crate::saved::ui_state::thread(state.session.thread_id());
        let by = if saved.title_source == title::USER {
            title::USER
        } else {
            title::AUTO
        };
        state.title = Some((saved.title.clone(), by));
        self.tell(ChatUpdate::Reset(state.items.clone()));
        self.tell(ChatUpdate::Title(saved.title));
        drop(state);
        self.restore_controls(&stored);
        self.refresh_changes();
        self.refresh_figures();
    }

    /// Fills the chat from the saved thread with this id.
    ///
    /// # Errors
    /// When there is no such thread.
    pub fn open(self: &Arc<Self>, thread: &str) -> Result<(), String> {
        let saved = vivianne_runtime::store::load(thread)
            .ok_or_else(|| format!("no saved thread: {thread}"))?;
        self.restore(saved);
        Ok(())
    }

    /// Writes the thread to disk. Nothing is written before anything has been said.
    fn save(&self, state: &State) {
        let Some(history) = state.session.history().filter(|h| !h.is_empty()) else {
            return;
        };
        crate::saved::ui_state::save_thread(state.session.thread_id(), state.session.controls());
        let (name, source) = title::decide(
            state.title.as_ref().map(|(t, s)| (t.as_str(), *s)),
            title::first_ask(history),
        );
        let thread = SavedThread {
            id: state.session.thread_id().to_owned(),
            workspace: self.workspace.display().to_string(),
            title: name,
            title_source: source.to_owned(),
            provider: state.selection.provider.clone(),
            model: state.selection.model.clone(),
            mode: state.mode,
            updated_at: vivianne_runtime::store::now(),
            history: history.to_vec(),
            parent: None,
        };
        // A failed save is not worth interrupting anyone for: the next turn saves again.
        if let Err(why) = vivianne_runtime::store::save(&thread) {
            vivianne_core::debuglog::log("app", format!("thread not saved: {why}"));
        }
    }
}
