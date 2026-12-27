//! Connects the UI to whatever answers: Vivianne's own agent loop, or a coding agent (Claude Code, Codex...)
//! run through the Agent Client Protocol. The work runs on a tokio runtime; the UI watches its events on a
//! channel (nothing is drawn here).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use tokio::runtime::Runtime;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use vivianne_ai::host::ModelRef;
use vivianne_core::context::ContextSource;
use vivianne_core::{Message, Mode, Role, Thinking};
use vivianne_providers::acp::{Acp, Line, PermissionRequest};
use vivianne_runtime::checkpoints;
use vivianne_runtime::{Agent, AgentEvent};
use vivianne_tools::confinement::{Confinement, SandboxMode};

mod handed;

use super::harness::{HarnessTurn, lines_of};
use super::remembering;
pub use super::turn::RESUME_PROMPT;
use super::turn::{begin_task, note_outcome, watch_turn};

/// What answers the conversation.
enum Engine {
    /// Vivianne's own loop on a chosen model.
    Own(Arc<Agent>),
    /// A coding agent, which runs its own tools in `workspace`.
    Harness {
        id: String,
        acp: Arc<Acp>,
        workspace: PathBuf,
        told: Arc<tokio::sync::Mutex<remembering::Told>>,
    },
}

pub(super) type Approvals = Arc<Mutex<HashMap<String, PermissionRequest>>>;

/// The conversation and what answers it.
pub struct Session {
    engine: Engine,
    runtime: Arc<Runtime>,
    /// Names this conversation to a coding agent, which keeps one session per thread.
    thread: String,
    /// `None` while a run owns it.
    history: Option<Vec<Message>>,
    /// The history as it was before the current run, restored if the run is stopped.
    before_run: Option<Vec<Message>>,
    task: Option<JoinHandle<()>>,
    /// Stops a coding agent's turn (its task is left to finish, so the agent is told to stop).
    stop: Option<CancellationToken>,
    /// Requests from the coding agent waiting for the user.
    approvals: Approvals,
    mode: Mode,
    /// The project folder the agent works in: what is checkpointed around each run.
    folder: PathBuf,
    /// The right to write this conversation, held while a run works (another Vivianne process is refused it).
    lease: Option<vivianne_runtime::lease::Lease>,
    /// Why the last send was not started, for the person.
    refused: Option<String>,
    /// The thread's one standing file access mode: its agents are built under it and its subagents share it.
    access: Confinement,
    /// Whether it wants agent teamwork, which its agents are built with.
    team: Option<bool>,
    /// Set while the message being sent is not the person's own words.
    from: Option<ContextSource>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").finish_non_exhaustive()
    }
}

/// A started run: events as they happen, then the final state.
pub struct Run {
    pub events: mpsc::UnboundedReceiver<AgentEvent>,
    pub done: oneshot::Receiver<Finished>,
}

impl std::fmt::Debug for Run {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Run").finish_non_exhaustive()
    }
}

pub struct Finished {
    history: Vec<Message>,
    pub error: Option<String>,
}

impl std::fmt::Debug for Finished {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Finished").finish_non_exhaustive()
    }
}

impl Session {
    #[must_use]
    pub fn new(agent: Agent, runtime: Arc<Runtime>, folder: PathBuf) -> Self {
        agent.set_mode(Mode::default());
        // What it starts with is what it keeps: changing a default later does not rewrite an open thread.
        let (access, team) = (agent.access(), Some(agent.has_team()));
        Self {
            access,
            team,
            engine: Engine::Own(Arc::new(agent)),
            runtime,
            thread: uuid::Uuid::new_v4().to_string(),
            history: Some(Vec::new()),
            before_run: None,
            task: None,
            stop: None,
            approvals: Approvals::default(),
            mode: Mode::default(),
            folder,
            lease: None,
            refused: None,
            from: None,
        }
    }

    /// Records what each run changed, when this conversation runs on Vivianne's own loop.
    #[must_use]
    pub fn change_recorder(&self) -> Option<Arc<vivianne_runtime::changes::Recorder>> {
        match &self.engine {
            Engine::Own(agent) => agent.changes().cloned(),
            Engine::Harness { .. } => None,
        }
    }

    /// Why the last [`send`](Self::send) did not start, once: another Vivianne is writing this conversation.
    pub fn take_refusal(&mut self) -> Option<String> {
        self.refused.take()
    }

    /// Says something to a run that is going: the agent adds it before its next model call. `false` for a coding agent
    /// that runs its own loop, which cannot be steered.
    pub fn steer(&self, text: &str) -> bool {
        match &self.engine {
            Engine::Own(agent) => {
                agent.steer(text);
                true
            }
            Engine::Harness { .. } => false,
        }
    }

    /// The runtime its runs work on.
    pub(super) fn runtime(&self) -> Arc<Runtime> {
        self.runtime.clone()
    }

    /// The project folder.
    #[must_use]
    pub fn folder(&self) -> &std::path::Path {
        &self.folder
    }

    /// What the agent is for from the next message on.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        if let Engine::Own(agent) = &self.engine {
            agent.set_mode(mode);
        }
    }

    /// The file access mode in force; none for a coding agent, which nothing here holds to one.
    #[must_use]
    pub fn sandbox(&self) -> Option<SandboxMode> {
        // The Superbot has no file tool for a mode to hold.
        if crate::superbot::is_folder(&self.folder) {
            return None;
        }
        match &self.engine {
            Engine::Own(agent) => Some(agent.sandbox()),
            Engine::Harness { .. } => None,
        }
    }

    /// What an agent replacing this thread's is built under.
    #[must_use]
    pub fn access(&self) -> Confinement {
        self.access.clone()
    }

    pub fn set_sandbox(&mut self, mode: SandboxMode) {
        self.access.set(mode);
        if let Engine::Own(agent) = &self.engine {
            agent.set_sandbox(mode);
        }
    }

    /// Whether the agent has the task board; none for a coding agent.
    #[must_use]
    pub fn team(&self) -> Option<bool> {
        match &self.engine {
            Engine::Own(agent) => Some(agent.has_team()),
            Engine::Harness { .. } => None,
        }
    }

    /// What the next agent built for this thread should have.
    #[must_use]
    pub fn team_wanted(&self) -> Option<bool> {
        self.team
    }

    pub fn want_team(&mut self, on: bool) {
        self.team = Some(on);
    }

    /// What is remembered with the thread.
    #[must_use]
    pub fn controls(&self) -> crate::saved::ui_state::ThreadControls {
        crate::saved::ui_state::ThreadControls {
            sandbox: Some(self.access.get().as_str().to_owned()),
            team: self.team,
        }
    }

    /// Starts from a saved conversation: its id (so usage and the file stay one thread) and what was said.
    pub fn restore(&mut self, id: String, history: Vec<Message>) {
        self.thread = id;
        self.history = Some(history);
        self.before_run = None;
    }

    /// Uses a right to write this conversation that was taken before it was read.
    pub(crate) fn hold(&mut self, lease: Option<vivianne_runtime::lease::Lease>) {
        self.lease = lease;
    }

    /// What has been said so far. `None` while a run owns it.
    #[must_use]
    pub fn history(&self) -> Option<&[Message]> {
        self.history.as_deref()
    }

    /// Our own agent, for the things that ask the model something on the side (a title).
    #[must_use]
    pub fn agent(&self) -> Option<Arc<Agent>> {
        match &self.engine {
            Engine::Own(agent) => Some(agent.clone()),
            Engine::Harness { .. } => None,
        }
    }

    /// The name usage is recorded under (`main:<this>`).
    #[must_use]
    pub fn thread_id(&self) -> &str {
        &self.thread
    }

    /// Answer from now on with `agent` (another model); the conversation so far is kept.
    pub fn switch_agent(&mut self, agent: Agent, window: Option<u32>) {
        agent.set_mode(self.mode);
        agent.set_sandbox(self.access.get());
        // The Overview reads the agent's board and subagents by thread before the next message.
        agent.set_thread(&self.thread);
        agent.set_context_window(window);
        self.engine = Engine::Own(Arc::new(agent));
    }

    /// Answer from now on with the coding agent `id`, working in `workspace`.
    pub fn use_harness(&mut self, id: &str, acp: Arc<Acp>, workspace: PathBuf) {
        // A coding agent runs its own tools: it is never the Superbot.
        if crate::superbot::is_folder(&workspace) {
            return;
        }
        self.engine = Engine::Harness {
            id: id.to_owned(),
            acp,
            workspace,
            told: Arc::default(),
        };
    }

    /// Start answering `text`. `None` if a run is already going.
    pub fn send(&mut self, text: String, thinking: Thinking) -> Option<Run> {
        self.send_with(text, Vec::new(), thinking)
    }

    /// The store pictures go to, when this conversation runs on Vivianne's own loop. A coding agent has its own way
    /// with files, so it has none here.
    #[must_use]
    pub fn attachment_store(&self) -> Option<Arc<vivianne_runtime::attachments::Store>> {
        match &self.engine {
            Engine::Own(agent) => agent.attachment_store().cloned(),
            Engine::Harness { .. } => None,
        }
    }

    /// [`send`](Self::send) with pictures attached to the message, as references to the store.
    pub fn send_with(
        &mut self,
        text: String,
        attachments: Vec<vivianne_core::attachment::AttachmentRef>,
        thinking: Thinking,
    ) -> Option<Run> {
        if self.history.is_none() {
            return None;
        }
        // One writer per conversation: another Vivianne working on this one must finish first.
        if self.lease.is_none() {
            match vivianne_runtime::store::lease(&self.thread) {
                Ok(lease) => self.lease = Some(lease),
                Err(why) => {
                    self.refused = Some(why.to_string());
                    return None;
                }
            }
        }
        let mut history = self.history.take()?;
        let text = begin_task(&self.thread, &self.folder, text);
        // A mention of another conversation becomes plain text, with a hidden snapshot of that conversation after it.
        let (text, snapshot) = self.mentions(text);
        let request = text.clone();
        self.before_run = Some(history.clone());
        let mut said = Message::new(Role::User, text.clone()).with_attachments(attachments);
        said.context = self.from.clone();
        history.push(said);
        history.extend(snapshot);
        let (events_tx, events) = mpsc::unbounded_channel();
        let (done_tx, done) = oneshot::channel();
        match &self.engine {
            Engine::Own(agent) => {
                let agent = agent.clone();
                // The subagent and schedule tools need to know which conversation is calling.
                agent.set_thread(&self.thread);
                let (events_tx, watcher) =
                    watch_turn(self.runtime.handle(), self.thread.clone(), events_tx);
                let (folder, thread) = (self.folder.display().to_string(), self.thread.clone());
                let (provider, model) = agent.primary();
                // The conversation is saved before every model request and before a step's tools run, so a crash
                // loses at most the step in flight and nothing happens in the world that was not saved first.
                {
                    let (thread, workspace, saved_provider, saved_model, mode) = (
                        self.thread.clone(),
                        self.folder.display().to_string(),
                        provider.clone(),
                        model.clone(),
                        self.mode,
                    );
                    agent.set_checkpoint(Some(vivianne_runtime::Checkpoint::new(move |history| {
                        vivianne_runtime::store::checkpoint(
                            &thread,
                            &workspace,
                            &saved_provider,
                            &saved_model,
                            mode,
                            history,
                        )
                    })));
                }
                let model = ModelRef {
                    id: model.clone(),
                    name: model,
                    provider,
                    ..ModelRef::default()
                };
                self.task = Some(self.runtime.spawn(async move {
                    let started = Instant::now();
                    // Before the model is asked: a baseline to compare the run against, so it can be undone; what memory
                    // already has on this, whether or not the model thinks to look; and the connection. None needs
                    // another's answer, so they are got together.
                    let partner = vivianne_multiplayer::global();
                    let _run = match &partner {
                        // In a project paired with a partner, their commits come in, and the agent hears what they did:
                        // after the baseline, which must not hold them, and before memory reads the conversation.
                        Some(mp) => {
                            let ready = async {
                                checkpoints::before_turn(&folder, &thread).await;
                                let path = std::path::Path::new(&folder);
                                let run = mp.before_run(path, &mut history).await;
                                remembering::recall_into(
                                    &mut history,
                                    &folder,
                                    &thread,
                                    &request,
                                    &events_tx,
                                )
                                .await;
                                run
                            };
                            Some(tokio::join!(ready, agent.warm()).0)
                        }
                        None => {
                            tokio::join!(
                                checkpoints::before_turn(&folder, &thread),
                                remembering::recall_into(
                                    &mut history,
                                    &folder,
                                    &thread,
                                    &request,
                                    &events_tx,
                                ),
                                agent.warm(),
                            );
                            None
                        }
                    };
                    let result = agent.run(&mut history, &events_tx, thinking).await;
                    checkpoints::after_turn(&folder, &thread).await;
                    let new = vivianne_runtime::history::since_request(&history, &request);
                    if let Some(mp) = &partner {
                        mp.after_run(std::path::Path::new(&folder), &request, new)
                            .await;
                    }
                    // The turn is noted in the project's memory (when memory is on for it).
                    remembering::after_turn(&folder, &model, &thread, &request, new).await;
                    drop(events_tx);
                    let error = result.err().map(|e| e.to_string());
                    note_outcome(&thread, error.as_deref());
                    watcher.finish(started, error.as_deref()).await;
                    let _ = done_tx.send(Finished { history, error });
                }));
            }
            Engine::Harness {
                id,
                acp,
                workspace,
                told,
            } => {
                let told = told.clone();
                let stop = CancellationToken::new();
                self.stop = Some(stop.clone());
                // What was said before this message, for an agent that wasn't there for it.
                let earlier: Vec<Line> =
                    self.before_run.as_deref().map(lines_of).unwrap_or_default();
                let (events_tx, watcher) =
                    watch_turn(self.runtime.handle(), self.thread.clone(), events_tx);
                let turn = HarnessTurn {
                    acp: acp.clone(),
                    id: id.clone(),
                    thread: self.thread.clone(),
                    cwd: workspace.display().to_string(),
                    text,
                    known: None,
                    earlier,
                    approvals: self.approvals.clone(),
                    plan_mode: self.mode == Mode::Plan,
                    bypass: self.mode == Mode::Auto,
                };
                let (folder, thread) = (self.folder.display().to_string(), self.thread.clone());
                self.task = Some(self.runtime.spawn(async move {
                    let started = Instant::now();
                    checkpoints::before_turn(&folder, &thread).await;
                    let mut turn = turn;
                    turn.known = remembering::for_agent(&folder, &thread, &request, &told).await;
                    let (reply, error) = turn.run(&events_tx, &stop).await;
                    note_outcome(&thread, error.as_deref());
                    checkpoints::after_turn(&folder, &thread).await;
                    drop(events_tx);
                    watcher.finish(started, error.as_deref()).await;
                    let said = (!reply.is_empty()).then(|| Message::assistant(reply, Vec::new()));
                    // A stopped turn leaves no note, as with Vivianne's own agent.
                    if !stop.is_cancelled() && (error.is_none() || said.is_some()) {
                        // A coding agent's model is its own: notes are turned into facts by the last one that
                        // worked here.
                        remembering::after_turn(
                            &folder,
                            &ModelRef::default(),
                            &thread,
                            &request,
                            said.as_slice(),
                        )
                        .await;
                    }
                    history.extend(said);
                    let _ = done_tx.send(Finished { history, error });
                }));
            }
        }
        Some(Run { events, done })
    }

    /// Stop the current run. The conversation goes back to how it was before
    /// the run, so the stopped message is not part of what the model sees.
    pub fn cancel(&mut self) {
        vivianne_runtime::ledger::finish(&self.thread, vivianne_runtime::ledger::Outcome::Stopped);
        match &self.engine {
            // The coding agent is told to stop and ends its own turn; aborting would leave it working.
            Engine::Harness { .. } => {
                if let Some(stop) = self.stop.take() {
                    stop.cancel();
                }
                self.task = None;
            }
            Engine::Own(_) => {
                if let Some(task) = self.task.take() {
                    task.abort();
                }
            }
        }
        // Anything the agent was still asking is refused.
        self.approvals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.lease = None;
        if let Some(before) = self.before_run.take() {
            // The run saved itself as it went; what the stopped run added is taken back out of the saved copy too.
            if matches!(self.engine, Engine::Own(_)) {
                // A thread of handed-over work, or of a phone's job, is its record, so it is kept.
                let kept = vivianne_runtime::store::whereabouts(&self.thread)
                    .is_some_and(|(_, origin)| origin.handed.is_some() || origin.job.is_some());
                let saved = if before.is_empty() && !kept {
                    vivianne_runtime::store::delete(&self.thread)
                } else {
                    vivianne_runtime::store::checkpoint(
                        &self.thread,
                        &self.folder.display().to_string(),
                        "",
                        "",
                        self.mode,
                        &before,
                    )
                };
                let _ = saved;
            }
            self.history = Some(before);
        }
    }

    /// What a coding agent's open question is about, exactly as it asked it. `None` for our own agent's, whose question
    /// carries the call's own id.
    pub(crate) fn wanted(&self, id: &str) -> Option<vivianne_providers::acp::ToolInfo> {
        self.approvals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .map(|request| request.tool.clone())
    }

    /// Whether a yes to our own agent's question may not stand for later ones.
    pub(crate) fn must_ask_each_time(&self, id: &str) -> bool {
        matches!(&self.engine, Engine::Own(agent) if agent.must_ask_each_time(id))
    }

    /// Answer a coding agent's request. `false` if it is no longer waiting.
    pub fn answer(&self, id: &str, allow: bool) -> bool {
        if let Engine::Own(agent) = &self.engine {
            return agent.answer(id, allow);
        }
        let request = self
            .approvals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        request.map(|r| r.answer(allow)).is_some()
    }

    /// The person's answer to the agent's questions. `Err` says why it was refused; a refused answer leaves the
    /// question open.
    pub fn answer_questions(
        &self,
        id: &str,
        answer: vivianne_interaction::Answer,
    ) -> Result<(), String> {
        match &self.engine {
            Engine::Own(agent) => agent.answer_questions(id, answer),
            _ => Err("this conversation asks no questions".to_owned()),
        }
    }

    /// The run ended without reporting (its task panicked). The conversation goes back to before the run, and the
    /// session can be used again.
    pub fn lost(&mut self) -> String {
        self.lease = None;
        self.task = None;
        self.stop = None;
        self.approvals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        if let Some(before) = self.before_run.take() {
            self.history = Some(before);
        }
        "The reply stopped unexpectedly. Your message was not kept; send it again.".to_owned()
    }

    /// Tell our own agent how large the model's window is.
    pub fn set_context_window(&self, tokens: Option<u32>) {
        if let Engine::Own(agent) = &self.engine {
            agent.set_context_window(tokens);
        }
    }

    /// Take back the history after a run.
    pub fn finish(&mut self, finished: Finished) -> Option<String> {
        self.lease = None;
        self.history = Some(finished.history);
        self.before_run = None;
        self.task = None;
        self.stop = None;
        finished.error
    }
}
