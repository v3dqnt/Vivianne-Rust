//! Connects the UI to whatever answers: Vivianne's own agent loop, or a coding agent (Claude Code, Codex...)
//! run through the Agent Client Protocol. The work runs on a tokio runtime; the UI watches its events on a
//! channel (no GPUI types here).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use serde_json::json;
use tokio::runtime::Runtime;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use vivianne_ai::ai::types::{CostBreakdown, Usage};
use vivianne_ai::host::ModelRef;
use vivianne_ai::inference::usage_store;
use vivianne_core::{Message, Mode, Role, Thinking};
use vivianne_providers::acp::{
    Acp, AcpEvent, Line, Outcome, PermissionRequest, PromptPart, TurnRequest,
};
use vivianne_runtime::checkpoints;
use vivianne_runtime::{Agent, AgentEvent};
use vivianne_tools::confinement::{Confinement, SandboxMode};

/// What answers the conversation.
enum Engine {
    /// Vivianne's own loop on a chosen model.
    Own(Arc<Agent>),
    /// A coding agent, which runs its own tools in `workspace`.
    Harness {
        id: String,
        acp: Arc<Acp>,
        workspace: PathBuf,
    },
}

type Approvals = Arc<Mutex<HashMap<String, PermissionRequest>>>;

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
}

/// A started run: events as they happen, then the final state.
pub struct Run {
    pub events: mpsc::UnboundedReceiver<AgentEvent>,
    pub done: oneshot::Receiver<Finished>,
}

pub struct Finished {
    history: Vec<Message>,
    pub error: Option<String>,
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
    pub fn controls(&self) -> crate::ui_state::ThreadControls {
        crate::ui_state::ThreadControls {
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
        self.engine = Engine::Harness {
            id: id.to_owned(),
            acp,
            workspace,
        };
    }

    /// Start answering `text`. `None` if a run is already going.
    pub fn send(&mut self, text: String, thinking: Thinking) -> Option<Run> {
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
        let (text, snapshot) = match vivianne_runtime::thread_refs::prepare_message(
            &self.thread,
            &self.folder.display().to_string(),
            &text,
            None,
        ) {
            Ok(prepared) => prepared,
            Err(why) => (
                format!("{text}\n\n(The conversation mentioned above could not be read: {why})"),
                None,
            ),
        };
        let request = text.clone();
        self.before_run = Some(history.clone());
        history.push(Message::new(Role::User, text.clone()));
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
                    // Memory tidies itself while nothing is working; this says something is.
                    let _working = vivianne_memory::sleep::Working::begin();
                    // A baseline to compare the run against, and a snapshot of what it left, so it can be undone.
                    checkpoints::before_turn(&folder, &thread).await;
                    // In a project paired with a partner: their commits come in, and the agent hears what they did.
                    let partner = vivianne_multiplayer::global();
                    let _run = match &partner {
                        Some(mp) => Some(
                            mp.before_run(std::path::Path::new(&folder), &mut history)
                                .await,
                        ),
                        None => None,
                    };
                    let first_new = history.len();
                    let result = agent.run(&mut history, &events_tx, thinking).await;
                    checkpoints::after_turn(&folder, &thread).await;
                    if let Some(mp) = &partner {
                        mp.after_run(
                            std::path::Path::new(&folder),
                            &request,
                            &history[first_new..],
                        )
                        .await;
                    }
                    // What the run did is noted in the project's memory (when memory is on for it).
                    if let Some(backend) = crate::backend::get() {
                        vivianne_memory::agent::after_run(
                            &folder,
                            &backend.events,
                            &model,
                            // What the desktop showed is not noted in memory.
                            &vivianne_runtime::history::without_desktop_content(&history)
                                [first_new..],
                        )
                        .await;
                    }
                    drop(events_tx);
                    let error = result.err().map(|e| e.to_string());
                    note_outcome(&thread, error.as_deref());
                    watcher.finish(started, error.as_deref()).await;
                    let _ = done_tx.send(Finished { history, error });
                }));
            }
            Engine::Harness { id, acp, workspace } => {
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
                    earlier,
                    approvals: self.approvals.clone(),
                    plan_mode: self.mode == Mode::Plan,
                    bypass: self.mode == Mode::Auto,
                };
                let (folder, thread) = (self.folder.display().to_string(), self.thread.clone());
                self.task = Some(self.runtime.spawn(async move {
                    let started = Instant::now();
                    checkpoints::before_turn(&folder, &thread).await;
                    let (reply, error) = turn.run(&events_tx, &stop).await;
                    note_outcome(&thread, error.as_deref());
                    checkpoints::after_turn(&folder, &thread).await;
                    drop(events_tx);
                    watcher.finish(started, error.as_deref()).await;
                    if !reply.is_empty() {
                        history.push(Message::assistant(reply, Vec::new()));
                    }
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
                let saved = if before.is_empty() {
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

/// What a turn did, as the watcher saw it go by.
#[derive(Debug, Default)]
struct TurnStats {
    tools: u32,
    /// The provider and model that answered last (a fallback may have answered), from its usage.
    model: Option<(String, String)>,
}

/// Sits between a turn and the chat: records each model call's usage against `thread` (so it is on disk before
/// the chat hears of it), counts tool calls and notes them, and passes every event on. Returns the sender the
/// turn writes to, and the watcher to finish once the turn is over.
fn watch_turn(
    runtime: &tokio::runtime::Handle,
    thread: String,
    chat: mpsc::UnboundedSender<AgentEvent>,
) -> (mpsc::UnboundedSender<AgentEvent>, Watcher) {
    let (tx, mut rx) = mpsc::unbounded_channel::<AgentEvent>();
    let task = runtime.spawn(async move {
        let mut stats = TurnStats::default();
        while let Some(event) = rx.recv().await {
            match &event {
                AgentEvent::Usage {
                    provider, model, ..
                } => {
                    stats.model = Some((provider.clone(), model.clone()));
                    record_usage(&thread, &event).await;
                    if let AgentEvent::Usage {
                        input,
                        output,
                        cache_read,
                        cost,
                        ..
                    } = &event
                    {
                        vivianne_runtime::ledger::record_usage(
                            &thread,
                            model,
                            input + cache_read,
                            *output,
                            *cost,
                        );
                    }
                }
                AgentEvent::ToolEnd { name, is_error, .. } => {
                    stats.tools += 1;
                    vivianne_runtime::ledger::record_step(&thread);
                    vivianne_telemetry::track(
                        "tool.call",
                        json!({ "tool": name, "ok": !is_error }),
                    );
                }
                _ => {}
            }
            // A chat that has gone away must not stop the rest being recorded.
            let _ = chat.send(event);
        }
        stats
    });
    (tx, Watcher(task))
}

/// The watcher's task: ends once every sender is dropped and everything sent has been recorded.
struct Watcher(JoinHandle<TurnStats>);

impl Watcher {
    /// Waits for the last events to be recorded, then notes the finished turn. `error` is why it failed, if it did.
    async fn finish(self, started: Instant, error: Option<&str>) {
        let stats = self.0.await.unwrap_or_default();
        let mut props = json!({
            "outcome": error.map_or("ok", error_kind),
            "ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "tools": stats.tools,
        });
        if let (Some((provider, model)), Some(object)) = (stats.model, props.as_object_mut()) {
            object.insert("provider".to_owned(), json!(provider));
            object.insert("model".to_owned(), json!(model));
        }
        vivianne_telemetry::track("turn.complete", props);
    }
}

/// What a resumed task is told, when the message that resumes it is this one.
pub const RESUME_PROMPT: &str = "Carry on with the task that was interrupted.";

/// Opens the ledger for the task a message starts. The message that resumes a cut-off task carries on under its
/// ledger (spend and checkpoints stay) and goes to the model with where the task stood; any other message is a new
/// task, with the limits from settings.
fn begin_task(thread: &str, folder: &std::path::Path, text: String) -> String {
    use vivianne_runtime::ledger;
    if text.trim() == RESUME_PROMPT
        && let Some(old) = ledger::get(thread).filter(|l| !l.status.is_over())
    {
        let resumed = ledger::resume(thread).unwrap_or(old);
        return format!("{}\n\n{RESUME_PROMPT}", resumed.briefing());
    }
    let settings = vivianne_ai::host::settings_blocking();
    let limit = |key: &str| settings["runLimits"][key].as_f64().filter(|v| *v > 0.0);
    ledger::begin(
        thread,
        &text,
        Some(&folder.display().to_string()),
        limit("capUsd"),
        limit("capHours"),
    );
    text
}

/// Notes how a run ended in its ledger: done, paused on a cap or an error, or waiting out a rate limit.
fn note_outcome(thread: &str, error: Option<&str>) {
    use vivianne_runtime::ledger::{self, Outcome};
    const RATE_LIMIT_WAIT_MS: u64 = 5 * 60 * 1000;
    let outcome = match error {
        Some(e) if error_kind(e) == "rate_limit" => Outcome::Waiting(
            ledger::now_ms() + RATE_LIMIT_WAIT_MS,
            "rate limited".to_owned(),
        ),
        // The ledger keeps a short reason; the transcript's notice has the whole error.
        Some(e) => Outcome::Paused(crate::shorten(e, 200)),
        None => match ledger::get(thread).and_then(|l| l.cap_reached(ledger::now_ms())) {
            Some(why) => Outcome::Paused(why),
            None => Outcome::Done,
        },
    };
    ledger::finish(thread, outcome);
}

/// A coarse, content-free name for why a turn failed. The message itself is never recorded.
fn error_kind(error: &str) -> &'static str {
    let error = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| error.contains(word));
    if has(&[
        "401",
        "403",
        "unauthorized",
        "api key",
        "sign in",
        "signed in",
        "authentication",
    ]) {
        "auth"
    } else if has(&["429", "rate limit", "quota"]) {
        "rate_limit"
    } else if has(&["timed out", "timeout"]) {
        "timeout"
    } else if has(&["connect", "dns", "network", "unreachable"]) {
        "network"
    } else {
        "error"
    }
}

/// A usage event as what the usage store takes, with the provider and model it names.
fn usage_of(event: &AgentEvent) -> Option<(Usage, &str, &str)> {
    let AgentEvent::Usage {
        provider,
        model,
        input,
        output,
        cache_read,
        cache_write,
        cost,
    } = event
    else {
        return None;
    };
    let clamp = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
    let usage = Usage {
        input: clamp(*input),
        output: clamp(*output),
        cache_read: clamp(*cache_read),
        cache_write: clamp(*cache_write),
        total_tokens: clamp(input.saturating_add(*output)),
        cost: cost.map(|total| CostBreakdown {
            total,
            ..CostBreakdown::default()
        }),
    };
    Some((usage, provider, model))
}

/// Records a model call's usage for the day, the model and the thread (`main:<thread>`).
async fn record_usage(thread: &str, event: &AgentEvent) {
    let Some((usage, provider, model)) = usage_of(event) else {
        return;
    };
    usage_store::record_usage(&usage, provider, model).await;
    usage_store::record_usage_tagged(&usage, provider, model, &format!("main:{thread}")).await;
}

/// One turn with a coding agent, and how its events become the chat's.
struct HarnessTurn {
    acp: Arc<Acp>,
    id: String,
    thread: String,
    cwd: String,
    text: String,
    earlier: Vec<Line>,
    approvals: Approvals,
    /// Look but do not change: the agent is held to its own read-only plan mode.
    plan_mode: bool,
    bypass: bool,
}

impl HarnessTurn {
    /// Runs the turn, sending its events on. Returns what the agent said and the failure, if any.
    async fn run(
        self,
        events: &mpsc::UnboundedSender<AgentEvent>,
        stop: &CancellationToken,
    ) -> (String, Option<String>) {
        let (acp_tx, mut acp_rx) = mpsc::unbounded_channel();
        let prompt = [PromptPart::Text(self.text.clone())];
        // The agent gets Vivianne's own tools, and the MCP servers the user has added, beside its own.
        let servers = super::own_tools::specs().await;
        let own = super::own_tools::for_turn(std::path::Path::new(&self.cwd), self.plan_mode);
        let request = TurnRequest {
            prompt: &prompt,
            earlier: &self.earlier,
            plan_mode: self.plan_mode,
            bypass: self.bypass,
            mcp_servers: &servers,
            own: Some(own),
        };
        let turn = async {
            let outcome = self
                .acp
                .run_turn(&self.thread, &self.id, &self.cwd, &request, &acp_tx, stop)
                .await;
            drop(acp_tx);
            outcome
        };
        let forward = async {
            let mut reply = String::new();
            let mut plans = 0_u32;
            while let Some(event) = acp_rx.recv().await {
                if let AcpEvent::Text(piece) = &event {
                    reply.push_str(piece);
                }
                if let AcpEvent::Plan(_) = &event {
                    plans += 1;
                }
                for mapped in self.map(event, plans) {
                    let _ = events.send(mapped);
                }
            }
            reply
        };
        let (outcome, reply) = tokio::join!(turn, forward);
        let error = match outcome.map(|end| end.outcome) {
            Ok(Outcome::Finished) => {
                let _ = events.send(AgentEvent::Done);
                None
            }
            Ok(Outcome::Stopped) => {
                let _ = events.send(AgentEvent::Stopped);
                None
            }
            Ok(Outcome::Failed(why)) | Err(why) => Some(why),
        };
        (reply, error)
    }

    /// The chat's events for one of the agent's.
    fn map(&self, event: AcpEvent, plans: u32) -> Vec<AgentEvent> {
        match event {
            AcpEvent::Text(piece) => vec![AgentEvent::Text(piece)],
            // Its reasoning is not shown.
            AcpEvent::Thought(_) => Vec::new(),
            AcpEvent::ToolStart { id, name, args } => {
                vec![AgentEvent::ToolStart { id, name, args }]
            }
            AcpEvent::ToolEnd {
                id,
                name,
                args,
                output,
                is_error,
            } => {
                vec![AgentEvent::ToolEnd {
                    id,
                    name,
                    output,
                    is_error,
                    details: None,
                    args: Some(args),
                }]
            }
            AcpEvent::Notice {
                title,
                text,
                is_error,
            } => {
                let id = format!("notice-{}-{plans}", self.thread);
                let args =
                    json!({ "title": title, "severity": if is_error { "error" } else { "info" } });
                vec![
                    AgentEvent::ToolStart {
                        id: id.clone(),
                        name: "notice".to_owned(),
                        args,
                    },
                    AgentEvent::ToolEnd {
                        id,
                        name: "notice".to_owned(),
                        output: text,
                        is_error,
                        details: None,
                        args: None,
                    },
                ]
            }
            // A plan that was removed leaves nothing to draw.
            AcpEvent::Plan(text) if text.is_empty() => Vec::new(),
            // The plan draws as the checklist tool does.
            AcpEvent::Plan(text) => {
                let id = format!("plan-{}-{plans}", self.thread);
                vec![
                    AgentEvent::ToolStart {
                        id: id.clone(),
                        name: "todo_write".to_owned(),
                        args: json!({}),
                    },
                    AgentEvent::ToolEnd {
                        id,
                        name: "todo_write".to_owned(),
                        output: text,
                        is_error: false,
                        details: None,
                        args: None,
                    },
                ]
            }
            AcpEvent::Usage(spent) => vec![AgentEvent::Usage {
                provider: spent.provider,
                model: spent.model,
                input: spent.input,
                output: spent.output,
                cache_read: spent.cache_read,
                cache_write: spent.cache_write,
                cost: spent.cost,
            }],
            AcpEvent::Permission(request) => {
                let title = request.why.clone().unwrap_or_else(|| {
                    format!("The coding agent wants to use {}", request.tool.name)
                });
                let id = format!("ask-{}", uuid::Uuid::new_v4());
                self.approvals
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(id.clone(), request);
                vec![AgentEvent::Approval { id, title }]
            }
        }
    }
}

/// The conversation as what a coding agent that joined late is told: who said what, in words.
fn lines_of(history: &[Message]) -> Vec<Line> {
    history
        .iter()
        .filter(|m| m.context.is_none())
        .filter_map(|m| match m.role {
            Role::User => Some(Line {
                who: "User",
                text: m.text.clone(),
            }),
            Role::Assistant => Some(Line {
                who: "Assistant",
                text: m.text.clone(),
            }),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_usage_event_becomes_the_stores_usage_and_an_unknown_cost_stays_unknown() {
        let event = |cost| AgentEvent::Usage {
            provider: "p".into(),
            model: "m".into(),
            input: 100,
            output: 20,
            cache_read: 3,
            cache_write: 4,
            cost,
        };
        let with_cost = event(Some(0.5));
        let (usage, provider, model) = usage_of(&with_cost).unwrap();
        assert_eq!(
            (
                usage.input,
                usage.output,
                usage.cache_read,
                usage.cache_write,
                usage.total_tokens
            ),
            (100, 20, 3, 4, 120)
        );
        assert_eq!(usage.cost.map(|c| c.total), Some(0.5));
        assert_eq!((provider, model), ("p", "m"));
        let unknown = event(None);
        assert_eq!(usage_of(&unknown).unwrap().0.cost, None);
        assert!(usage_of(&AgentEvent::Done).is_none());
    }

    #[test]
    fn a_failed_turn_is_noted_by_kind_and_never_by_message() {
        assert_eq!(error_kind("401 Unauthorized: bad key sk-secret"), "auth");
        assert_eq!(error_kind("429 Too Many Requests"), "rate_limit");
        assert_eq!(error_kind("request timed out"), "timeout");
        assert_eq!(error_kind("something odd in /home/me/project"), "error");
    }

    #[tokio::test]
    async fn the_watcher_passes_every_event_on_and_counts_the_tools() {
        let (chat, mut seen) = mpsc::unbounded_channel();
        let (tx, watcher) = watch_turn(
            &tokio::runtime::Handle::current(),
            "thread-test".to_owned(),
            chat,
        );
        tx.send(AgentEvent::Text("hi".into())).unwrap();
        tx.send(AgentEvent::Done).unwrap();
        drop(tx);
        let stats = watcher.0.await.unwrap();
        assert_eq!(stats.tools, 0);
        assert_eq!(seen.recv().await, Some(AgentEvent::Text("hi".into())));
        assert_eq!(seen.recv().await, Some(AgentEvent::Done));
        assert_eq!(
            seen.recv().await,
            None,
            "the chat's channel closes when the turn's does"
        );
    }

    #[test]
    fn a_late_agent_is_told_what_the_user_and_assistant_said_and_nothing_else() {
        let history = vec![
            Message::new(Role::User, "hi".to_owned()),
            Message::assistant("hello".to_owned(), Vec::new()),
            Message::tool_result("c1", "output".to_owned()),
        ];
        let lines = lines_of(&history);
        assert_eq!(
            lines,
            vec![
                Line {
                    who: "User",
                    text: "hi".into()
                },
                Line {
                    who: "Assistant",
                    text: "hello".into()
                }
            ]
        );
    }
}
