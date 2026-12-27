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
mod calls;
mod commands;
mod composer;
mod controls;
mod figures;
mod handed;
mod models;
mod others;
mod phone;
mod routing;
mod signin;
mod steps;
mod typed;
mod undo;
mod work;
pub(crate) use handed::{is_from_computers, note_of};
pub use signin::SignIn;

pub use agent_models::{AgentModelChoice, AgentModels, agent_menu};
pub use commands::{Asked, Suggestion};
pub use controls::{Choice, Choices, Controls, choices, choices_here, needs_risk_ok};
pub use figures::Figures;
pub(crate) use phone::Here;
pub use steps::Step;
pub use undo::turn_to_cut;

const CANNOT_STEER: &str = "This coding agent cannot be told anything while it works. Your message goes to it when it has finished.";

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
    /// The agent was told something by its own checks, for a toast: which check, and what it said.
    Nudge {
        from: String,
        text: String,
    },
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
    /// What was said during a turn and waits for it to end, oldest first. The whole list, replaced.
    Queue(Vec<QueuedMessage>),
}

/// A message said while a turn works. The agent does not read it until the turn ends, unless the person asks it to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QueuedMessage {
    pub id: u32,
    pub text: String,
    /// What was attached: a picture as the store's own copy of it (so it cannot change while it waits), a file as given.
    #[serde(skip)]
    pub files: Vec<PathBuf>,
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
    /// A run has begun in plan mode since it was entered: only then is the last reply a plan, and not something said
    /// before the person switched to planning.
    planned: bool,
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
    /// What the message box holds and was set to, kept between launches (`saved::composer`).
    box_: composer::Held,
    /// The model this turn was routed to, when routing moved it off `selection`.
    routed: Option<Selection>,
    /// What was said during the turn under way, sent as one message when it ends.
    queued: Vec<QueuedMessage>,
    /// The id the next queued message gets.
    next_queued: u32,
    /// Set while a job from the phone runs in this conversation: where what the person does here goes.
    phone: Option<UnboundedSender<Here>>,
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
        // The window's model button names the model from the first moment, not only after one is picked.
        if !selection.model.is_empty() {
            let _ = updates.send(ChatUpdate::Model {
                provider: selection.provider.clone(),
                model: selection.model.clone(),
            });
        }
        Arc::new(Self {
            state: Mutex::new(State {
                session,
                items: Vec::new(),
                running: false,
                title: None,
                mode: Mode::default(),
                before_plan: Mode::Ask,
                planned: false,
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
                box_: composer::Held::default(),
                routed: None,
                queued: Vec::new(),
                next_queued: 0,
                phone: None,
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

    /// Sends a message. While a run works, its words wait in a queue that is sent when the turn ends: the agent does
    /// not read them before then unless the person asks ([`read_now`](Self::read_now)).
    pub fn send(self: &Arc<Self>, message: Message) -> Taken {
        let mut state = self.lock();
        if state.running {
            let text = message.text.trim();
            let files = match state.session.attachment_store() {
                Some(store) => super::pictures::pin(&store, &message.attachments),
                None => message.attachments.clone(),
            };
            if text.is_empty() && files.is_empty() {
                return Taken::Nothing;
            }
            let id = state.next_queued;
            state.next_queued += 1;
            state.queued.push(QueuedMessage {
                id,
                text: text.to_owned(),
                files,
            });
            self.tell(ChatUpdate::Queue(state.queued.clone()));
            return Taken::Words;
        }
        if !message.text.trim().is_empty() || !message.attachments.is_empty() {
            if let Some(config) = routing::wanted(&state) {
                self.send_routed(state, config, message);
                return Taken::All;
            }
        }
        self.unroute(&mut state);
        let Some(run) = self.prepare(&mut state, &message) else {
            return Taken::Nothing;
        };
        self.start(state, run);
        Taken::All
    }

    /// Starts a turn with a message and puts it in the transcript. `None` if nothing started.
    fn prepare(self: &Arc<Self>, state: &mut State, message: &Message) -> Option<Run> {
        let all: Vec<AttachedFile> = message
            .attachments
            .iter()
            .filter_map(|p| AttachedFile::from_path(p))
            .collect();
        if message.text.trim().is_empty() && all.is_empty() {
            return None;
        }
        let quoted: String = message
            .quotes
            .iter()
            .map(|q| vivianne_runtime::quotes::quote(q))
            .collect();
        let typed = vivianne_tools::skill_tool::expand_slash(&message.text, &self.workspace)
            .unwrap_or_else(|| message.text.clone());
        // Pictures go as pictures (when the conversation runs on our own loop); the rest is inlined or named as before.
        let (pictures, files) = match state.session.attachment_store() {
            Some(store) => super::pictures::split(&store, &all),
            None => (Vec::new(), all.clone()),
        };
        let composed = compose_message(&typed, &files);
        let composed = if composed.trim().is_empty() {
            display_message("", &all)
        } else {
            composed
        };
        let sent = format!("{quoted}{composed}");
        state.thinking = message.thinking;
        let Some(run) = state.session.send_with(sent, pictures, message.thinking) else {
            if let Some(why) = state.session.take_refusal() {
                self.push(state, Item::Alert(NoticeKind::Warning, why));
            }
            return None;
        };
        if state.title.is_none() {
            self.name_thread(state, &message.text);
        }
        let shown = format!("{quoted}{}", display_message(&message.text, &all));
        self.push(state, Item::User(shown));
        Some(run)
    }

    /// Follows a run the session has started.
    fn start(self: &Arc<Self>, mut state: MutexGuard<'_, State>, run: Run) {
        state.running = true;
        state.planned = state.mode == Mode::Plan;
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

    /// Sends each changed item once and clears the list.
    fn tell_updates(&self, items: &[Item], changed: &mut Vec<usize>) {
        for index in changed.drain(..) {
            self.tell(ChatUpdate::Updated {
                index,
                item: items[index].clone(),
            });
        }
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
            let mut changed: Vec<usize> = Vec::new();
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
                    if let AgentEvent::Nudge { from, text } = event {
                        self.tell(ChatUpdate::Nudge {
                            from: from.clone(),
                            text: text.clone(),
                        });
                    }
                    if let AgentEvent::Approval { id, title } = event {
                        self.ask_outside(&state, id, title);
                    }
                    match items::apply(&mut state.items, event) {
                        Change::Nothing => {}
                        Change::Appended => {
                            self.tell_updates(&state.items, &mut changed);
                            if let Some(item) = state.items.last() {
                                self.tell(ChatUpdate::Appended(item.clone()));
                            }
                        }
                        // Many pieces of one reply arrive in a batch: the item is sent once, as it stands at the end.
                        Change::Updated(index) => {
                            if !changed.contains(&index) {
                                changed.push(index);
                            }
                        }
                    }
                }
                self.tell_updates(&state.items, &mut changed);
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
        self.settle_rows(&mut state);
        // Saved before the end is said, so whoever hears it finds the thread on disk.
        self.save(&state);
        crate::sync::reply_saved();
        state.running = false;
        crate::tuning::run_ended();
        self.tell(ChatUpdate::Running(false));
        Self::release(&mut state);
        drop(state);
        self.say_outside();
        self.refresh_changes();
        // The agent may have changed branch.
        self.refresh_figures();
        // What the person said meanwhile comes before what an automation has left to say.
        self.send_queued();
        self.next_step();
        self.watch_jobs();
    }

    /// Ends the tool rows a finished or stopped run left waiting, so none shows as running with nothing behind it.
    fn settle_rows(&self, state: &mut State) {
        for index in items::settle(&mut state.items) {
            let item = state.items[index].clone();
            self.tell(ChatUpdate::Updated { index, item });
        }
    }

    /// Stops the run in progress.
    pub fn cancel(self: &Arc<Self>) {
        let mut state = self.lock();
        if !state.running || Self::tell_phone(&state, Here::Stop) {
            return;
        }
        state.session.cancel();
        state.steps.clear();
        state.run += 1;
        state.running = false;
        crate::tuning::run_ended();
        self.settle_rows(&mut state);
        self.push(&mut state, Item::Notice("Stopped.".to_owned()));
        self.tell(ChatUpdate::Running(false));
        Self::release(&mut state);
        drop(state);
        // Stopping ends the turn, so what was said meanwhile is the next message.
        self.send_queued();
    }

    /// Takes a queued message out of the queue and says it to the run under way: the agent reads it before its next
    /// model call, which is as soon as the step it is in has ended. `false` if it is not queued any more, or the
    /// agent cannot be told anything mid-turn (it stays queued and goes when the turn ends).
    pub fn read_now(&self, id: u32) -> bool {
        let mut state = self.lock();
        let Some(at) = state.queued.iter().position(|m| m.id == id) else {
            return false;
        };
        if !state.running {
            // The turn ended while the click was on its way: the end of the turn sends it.
            return false;
        }
        if !state.queued[at].files.is_empty() {
            // Pictures and files cannot be said mid-turn: it goes when the turn ends.
            return false;
        }
        let text = state.queued[at].text.clone();
        if !state.session.steer(&text) {
            self.push(&mut state, Item::Notice(CANNOT_STEER.to_owned()));
            return false;
        }
        state.queued.remove(at);
        self.tell(ChatUpdate::Queue(state.queued.clone()));
        self.push(&mut state, Item::User(text));
        true
    }

    /// Takes a message back out of the queue, unsent. `false` if it was not there.
    pub fn unqueue(&self, id: u32) -> bool {
        let mut state = self.lock();
        let before = state.queued.len();
        state.queued.retain(|m| m.id != id);
        let removed = state.queued.len() != before;
        if removed {
            self.tell(ChatUpdate::Queue(state.queued.clone()));
        }
        removed
    }

    /// The words that waited for the turn to end, sent as the next message. Nothing when none waited or a turn is
    /// under way.
    fn send_queued(self: &Arc<Self>) {
        let (text, files, thinking) = {
            let mut state = self.lock();
            if state.running || state.queued.is_empty() {
                return;
            }
            let (texts, files): (Vec<String>, Vec<Vec<PathBuf>>) =
                state.queued.drain(..).map(|m| (m.text, m.files)).unzip();
            let texts: Vec<String> = texts.into_iter().filter(|t| !t.is_empty()).collect();
            self.tell(ChatUpdate::Queue(Vec::new()));
            (
                texts.join("\n\n"),
                files.into_iter().flatten().collect::<Vec<_>>(),
                state.thinking,
            )
        };
        let mut message = Message::words(&text, thinking);
        message.attachments = files;
        self.send(message);
    }

    /// The person's answer to a request that waits. `false` if it no longer does.
    pub fn answer(&self, id: &str, allow: bool) -> bool {
        // Answered here, so a notification asking the same thing is taken down.
        crate::notify::withdraw(id);
        let mut state = self.lock();
        let waiting = Self::tell_phone(&state, Here::Answer(id.to_owned(), allow))
            || state.session.answer(id, allow);
        self.show_answer(&mut state, id, allow);
        waiting
    }

    /// The person's answer to the agent's questions. `Err` says why it was refused, and the question stays open.
    pub fn answer_questions(
        self: &Arc<Self>,
        id: &str,
        answer: vivianne_interaction::Answer,
    ) -> Result<(), String> {
        if id.starts_with(items::LATE) {
            return self.answer_late(id, answer);
        }
        let mut state = self.lock();
        state.session.answer_questions(id, answer.clone())?;
        self.heard_answer(&answer);
        if let Some(index) = items::answer_question(&mut state.items, id, &answer) {
            let item = state.items[index].clone();
            self.tell(ChatUpdate::Updated { index, item });
        }
        Ok(())
    }

    /// The answer to a question that was open when the app closed: its run is gone, so what the person chose is sent as
    /// their next message, with the question it answers, and the agent carries on from there.
    fn answer_late(
        self: &Arc<Self>,
        id: &str,
        answer: vivianne_interaction::Answer,
    ) -> Result<(), String> {
        let mut state = self.lock();
        if state.running {
            return Err("wait for the run under way to finish".to_owned());
        }
        let questions = state
            .items
            .iter()
            .find_map(|item| match item {
                Item::Question {
                    id: open,
                    questions,
                    answer: None,
                } if open == id => Some(questions.clone()),
                _ => None,
            })
            .ok_or_else(|| "that question is no longer open".to_owned())?;
        vivianne_interaction::validate::check_answer(&questions, &answer)?;
        self.heard_answer(&answer);
        if let Some(index) = items::answer_question(&mut state.items, id, &answer) {
            let item = state.items[index].clone();
            self.tell(ChatUpdate::Updated { index, item });
        }
        let thinking = state.thinking;
        drop(state);
        let text = format!(
            "My answers to the questions you asked before the app was closed:
{}",
            vivianne_interaction::tool::render(&questions, &answer)
        );
        self.send(Message::words(&text, thinking));
        Ok(())
    }

    /// Fills the chat from a saved thread: what was said, its name and its mode.
    /// `false`, and nothing changes, while a reply is under way.
    pub fn restore(self: &Arc<Self>, saved: SavedThread) -> bool {
        let mut state = self.lock();
        if state.running {
            return false;
        }
        let (provider, model) = (saved.provider.clone(), saved.model.clone());
        state.items = items::from_history(&saved.history);
        crate::chat::calls::merge(&mut state.items, crate::chat::calls::load(&saved.id));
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
        // A thread a coding agent worked in goes on with that agent, not with the model last picked.
        if provider == crate::chat::models::AGENT_PROVIDER
            && !crate::superbot::is_folder(&self.workspace)
            && let Some(services) = crate::services::get()
        {
            state
                .session
                .use_harness(&model, services.acp.clone(), self.workspace.clone());
            state.selection = vivianne_providers::env::Selection {
                provider: provider.clone(),
                model: model.clone(),
            };
            self.tell(ChatUpdate::Model {
                provider: provider.clone(),
                model: model.clone(),
            });
            if state.session.sandbox().is_some_and(|mode| {
                mode != vivianne_tools::confinement::SandboxMode::DangerFullAccess
            }) {
                self.push(&mut state, Item::Notice("This thread goes on with its coding agent, which uses its own tools. The file access mode does not hold it.".to_owned()));
            }
            self.tell_controls(&state);
        }
        self.tell(ChatUpdate::Title(saved.title));
        // Any other thread goes on with the model it last used, when that provider still has a key.
        let resume = (provider != crate::chat::models::AGENT_PROVIDER
            && !model.is_empty()
            && (state.selection.provider != provider || state.selection.model != model))
            .then(|| {
                state
                    .models
                    .iter()
                    .find(|m| m.provider == provider && m.id == model)
                    .cloned()
                    .unwrap_or_else(|| crate::chat::models::ModelChoice {
                        provider: provider.clone(),
                        id: model.clone(),
                        name: model.clone(),
                        context_window: None,
                        tools: None,
                        agent_models: Vec::new(),
                    })
            });
        let (team, access) = (state.session.team_wanted(), state.session.access());
        drop(state);
        if let Some(choice) = resume
            && let Ok(agent) = crate::chat::setup::agent_for(
                &choice.provider,
                &choice.id,
                &self.workspace,
                team,
                Some(access),
            )
        {
            self.use_agent(agent, &choice);
        }
        self.restore_controls(&stored);
        self.refresh_changes();
        self.refresh_figures();
        true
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

    /// A conversation in the Superbot's folder is marked as the Superbot's. A plain origin leaves what the file says.
    fn origin(&self, thread: &str) -> vivianne_runtime::origin::Origin {
        use vivianne_runtime::origin::{By, Origin};
        if !crate::superbot::is_folder(&self.workspace) {
            return Origin::default();
        }
        let mut origin = vivianne_runtime::store::whereabouts(thread).map_or_else(
            || Origin {
                by: By::SuperbotHere,
                ..Origin::default()
            },
            |(_, kept)| kept,
        );
        (origin.bot, origin.failed) = (true, false);
        origin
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
            origin: self.origin(state.session.thread_id()),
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
