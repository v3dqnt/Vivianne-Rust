//! Subagents: the agents a thread's agent starts for a piece of work. Each runs on its own history in a task,
//! alone in a registry the tools look things up in, so a parent can start several, go on with its own work, and
//! come back for the answers.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;
use vivianne_core::{Message, Role, Thinking};
use vivianne_providers::Spent;

use super::coding::{self, CodingAgents, CodingJob};
use super::metering;
use super::{AgentSpec, Caller, Spawner};
use crate::{Agent, AgentEvent};

/// Most subagents working at once, across every thread, when the settings do not say otherwise.
pub const MAX_ACTIVE: usize = crate::config::stored::DEFAULT_MAX_ACTIVE_SUBAGENTS;
/// The limit the settings may set (see `set_max_active`).
static ACTIVE_LIMIT: AtomicUsize = AtomicUsize::new(MAX_ACTIVE);
const MAX_ACTIVE_RANGE: (usize, usize) = crate::config::stored::MAX_ACTIVE_RANGE;
/// Longest an answer is that goes back into a parent's context.
#[allow(dead_code)]
const MAX_OUTPUT_CHARS: usize = 30_000;
/// How many finished subagents the registry keeps (the most recent): each holds its answer, which can be 30,000
/// characters, so without a limit a long session grows with every subagent it ever started.
const KEEP_FINISHED: usize = 50;
/// The most subagents one machine has working or waiting their turn: past the live limit they queue, up to this.
const MAX_WAITING: usize = 512;
static SLOT_FREED: tokio::sync::Notify = tokio::sync::Notify::const_new();

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Running,
    Completed(String),
    Failed(String),
    Cancelled(Option<String>),
}

impl Status {
    #[must_use]
    pub fn is_done(&self) -> bool {
        !matches!(self, Self::Running)
    }
}

/// One subagent.
#[derive(Debug)]
pub struct Handle {
    pub id: String,
    /// What the parent calls it: `agent-1`, or a name it chose.
    pub name: String,
    pub description: String,
    pub profile: String,
    /// The thread that started it: the only one that can see it.
    pub thread: String,
    started: Instant,
    status: Mutex<Status>,
    finished: watch::Sender<bool>,
    pub(super) cancel: CancellationToken,
    tool_calls: AtomicU32,
    /// It holds one of the live slots (it is not waiting its turn).
    live: std::sync::atomic::AtomicBool,
}

impl Handle {
    /// Whether it has stopped, without copying its answer.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_done()
    }

    #[must_use]
    pub fn status(&self) -> Status {
        self.status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn finish(&self, status: Status) {
        *self.status.lock().unwrap_or_else(PoisonError::into_inner) = status;
        self.finished.send_replace(true);
        if self.live.swap(false, Ordering::Relaxed) {
            SLOT_FREED.notify_waiters();
        }
    }

    /// Waits for one of the live slots, unless it is stopped first. `false` if it was stopped while waiting.
    async fn take_slot(&self) -> bool {
        loop {
            let freed = SLOT_FREED.notified();
            tokio::pin!(freed);
            freed.as_mut().enable();
            {
                let all = Registry::global()
                    .all
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if all
                    .iter()
                    .filter(|h| h.live.load(Ordering::Relaxed))
                    .count()
                    < max_active()
                {
                    self.live.store(true, Ordering::Relaxed);
                    return true;
                }
            }
            tokio::select! {
                () = freed => {}
                () = self.cancel.cancelled() => return false,
            }
        }
    }

    /// Started, but waiting for one of the live slots.
    #[must_use]
    pub fn waiting(&self) -> bool {
        !self.is_done() && !self.live.load(Ordering::Relaxed) && !super::hive::is_foreman(&self.id)
    }

    /// Tool calls so far, and seconds since it started.
    #[must_use]
    pub fn progress(&self) -> (u32, u64) {
        (
            self.tool_calls.load(Ordering::Relaxed),
            self.started.elapsed().as_secs(),
        )
    }

    pub(super) fn count_tool_call(&self) {
        self.tool_calls.fetch_add(1, Ordering::Relaxed);
    }

    /// Settles it, unless a kill already did and said why.
    pub(super) fn settle(&self, status: Status) {
        if !self.is_done() {
            self.finish(status);
        }
    }

    /// Stops it, if it is still working. True when it was.
    pub fn kill(&self, reason: Option<String>) -> bool {
        if self.is_done() {
            return false;
        }
        self.cancel.cancel();
        // The driver sees the cancellation and settles it; this settles it first for a caller that looks at once.
        self.finish(Status::Cancelled(reason));
        true
    }

    /// Waits until it is done, or `limit` passes. The status then.
    pub async fn wait(&self, limit: Duration) -> Status {
        let mut done = self.finished.subscribe();
        let _ = tokio::time::timeout(limit, done.wait_for(|d| *d)).await;
        self.status()
    }

    /// One line for a list or a result: name, state, what it is, how long.
    #[must_use]
    pub fn summary(&self) -> String {
        let state = match self.status() {
            Status::Running if self.waiting() => "waiting its turn".to_owned(),
            Status::Running => "running".to_owned(),
            Status::Completed(_) => "completed".to_owned(),
            Status::Failed(e) => format!("failed: {e}"),
            Status::Cancelled(_) => "cancelled".to_owned(),
        };
        format!(
            "{} ({}): {state}, {} · {} tool calls · {}s",
            self.name,
            self.id,
            self.description,
            self.tool_calls.load(Ordering::Relaxed),
            self.started.elapsed().as_secs()
        )
    }

    /// What it answered, or why it has no answer.
    #[must_use]
    pub fn report(&self) -> String {
        match self.status() {
            Status::Running => format!("{} is still working.", self.name),
            Status::Completed(text) if text.trim().is_empty() => {
                format!("{} finished without saying anything.", self.name)
            }
            Status::Completed(text) => text,
            Status::Failed(e) => format!("{} failed: {e}", self.name),
            Status::Cancelled(reason) => format!(
                "{} was stopped{}.",
                self.name,
                reason.map(|r| format!(": {r}")).unwrap_or_default()
            ),
        }
    }
}

/// Every subagent started in this run of the app.
#[derive(Debug, Default)]
pub struct Registry {
    all: Mutex<Vec<Arc<Handle>>>,
}

impl Registry {
    #[must_use]
    pub fn global() -> &'static Self {
        static REGISTRY: OnceLock<Registry> = OnceLock::new();
        REGISTRY.get_or_init(Self::default)
    }

    fn all(&self) -> Vec<Arc<Handle>> {
        self.all
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// What `thread` started, oldest first.
    #[must_use]
    pub fn of(&self, thread: &str) -> Vec<Arc<Handle>> {
        self.all()
            .into_iter()
            .filter(|h| h.thread == thread)
            .collect()
    }

    /// One of them, by id or by name: a thread cannot reach another thread's subagents by guessing.
    #[must_use]
    pub fn get(&self, thread: &str, id_or_name: &str) -> Option<Arc<Handle>> {
        let mine = self.of(thread);
        mine.iter()
            .rev()
            .find(|h| h.id == id_or_name || h.name == id_or_name)
            .cloned()
    }

    #[must_use]
    pub fn active(&self) -> usize {
        self.all().iter().filter(|h| !h.is_done()).count()
    }

    /// The next free `agent-N` for `thread`.
    #[must_use]
    #[allow(clippy::maybe_infinite_iter)]
    pub fn next_name(&self, thread: &str) -> String {
        let used = self.of(thread);
        (1..)
            .map(|n| format!("agent-{n}"))
            .find(|name| !used.iter().any(|h| &h.name == name))
            .unwrap_or_default()
    }
}

/// Stops every subagent `thread` still has working: what the person stopped does not go on behind their back.
pub(crate) fn stop_all(thread: &str, reason: &str) {
    for handle in Registry::global().of(thread) {
        handle.kill(Some(reason.to_owned()));
    }
}

/// A name the parent may choose: lower-case, starts with a letter, up to 32 characters, never `lead`.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    name != "lead"
        && name.len() <= 32
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// What to start.
#[allow(missing_debug_implementations)]
pub struct Start {
    pub name: String,
    pub description: String,
    pub profile: String,
    pub prompt: String,
    pub spec: AgentSpec,
}

/// Forgets the oldest finished entries beyond `keep`. A forgotten one is no longer found by `task_output`.
fn prune(all: &mut Vec<Arc<Handle>>, keep: usize) {
    let finished = all.iter().filter(|h| h.is_done()).count();
    let mut drop_oldest = finished.saturating_sub(keep);
    all.retain(|h| {
        if drop_oldest > 0 && h.is_done() {
            drop_oldest -= 1;
            return false;
        }
        true
    });
}

/// Sets how many subagents may work at once (the settings' `maxActiveSubagents`, from the surface that builds a run).
pub fn set_max_active(limit: usize) {
    ACTIVE_LIMIT.store(
        limit.clamp(MAX_ACTIVE_RANGE.0, MAX_ACTIVE_RANGE.1),
        Ordering::Relaxed,
    );
}

/// How many subagents may work at once now.
#[must_use]
pub fn max_active() -> usize {
    ACTIVE_LIMIT.load(Ordering::Relaxed)
}

/// Whether one more subagent fits: `Err` names the limit when `active` already reaches `limit`.
fn room_left(active: usize, limit: usize) -> Result<(), String> {
    if active < limit {
        return Ok(());
    }
    Err(format!(
        "{limit} subagents are already working or waiting. Wait for some to finish (task_output, wait_tasks) or stop one (kill_task) first."
    ))
}

/// A new running entry for `caller`, if there is room for one.
fn register(
    caller: &Caller,
    name: String,
    description: String,
    profile: String,
) -> Result<Arc<Handle>, String> {
    let registry = Registry::global();
    let mut all = registry.all.lock().unwrap_or_else(PoisonError::into_inner);
    prune(&mut all, KEEP_FINISHED);
    room_left(all.iter().filter(|h| !h.is_done()).count(), MAX_WAITING)?;
    let (finished, _) = watch::channel(false);
    let handle = Arc::new(Handle {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        description,
        profile,
        thread: caller.thread.clone(),
        started: Instant::now(),
        status: Mutex::new(Status::Running),
        finished,
        cancel: CancellationToken::new(),
        tool_calls: AtomicU32::new(0),
        live: std::sync::atomic::AtomicBool::new(false),
    });
    all.push(handle.clone());
    Ok(handle)
}

/// Starts a subagent for the caller and returns at once; it works in the background.
///
/// # Errors
/// Too many are working, or its agent cannot be built.
pub fn start(
    spawner: &dyn Spawner,
    caller: &Caller,
    request: Start,
) -> Result<Arc<Handle>, String> {
    let agent = spawner.build(&request.spec)?;
    let handle = register(caller, request.name, request.description, request.profile)?;
    // One level down: what it calls sees itself as a subagent and cannot start more.
    let child = Caller {
        depth: caller.depth + 1,
        mode: request.spec.mode,
        member: Some(super::Member {
            id: handle.id.clone(),
            name: handle.name.clone(),
        }),
        ..caller.clone()
    };
    let driver = handle.clone();
    let foreman = request.spec.foreman;
    tokio::spawn(super::scope(child, async move {
        // A foreman mostly waits on its squad, so it does not take a slot its workers need.
        if foreman || driver.take_slot().await {
            drive(agent, request.prompt, driver).await;
        } else {
            driver.settle(Status::Cancelled(None));
        }
    }));
    Ok(handle)
}

/// [`start`] for a coding agent from the registry.
///
/// # Errors
/// Too many are working.
pub fn start_coding(
    agents: Arc<dyn CodingAgents>,
    caller: &Caller,
    name: String,
    description: String,
    job: CodingJob,
) -> Result<Arc<Handle>, String> {
    let handle = register(caller, name, description, job.agent.clone())?;
    // Asked here: the task that drives it is not within the parent's tool call.
    let edits = crate::edits::current();
    let driver = handle.clone();
    tokio::spawn(async move {
        // It writes files itself, so the folder is marked as worked in for as long as it runs.
        let turn = match &edits {
            Some(edits) => Some(edits.turn(None, &[]).await),
            None => None,
        };
        if driver.take_slot().await {
            coding::drive(agents, job, driver).await;
        } else {
            driver.settle(Status::Cancelled(None));
        }
        if let Some(turn) = turn {
            turn.finish().await;
        }
    });
    Ok(handle)
}

async fn drive(agent: Agent, prompt: String, handle: Arc<Handle>) {
    let mut history = vec![Message::new(Role::User, prompt)];
    let (events, mut seen) = mpsc::unbounded_channel();
    let counter = handle.clone();
    let thread = handle.thread.clone();
    let agent = Arc::new(agent);
    let asker = agent.clone();
    let counting = tokio::spawn(async move {
        while let Some(event) = seen.recv().await {
            match event {
                AgentEvent::ToolStart { .. } => counter.count_tool_call(),
                AgentEvent::Usage {
                    provider,
                    model,
                    input,
                    output,
                    cache_read,
                    cache_write,
                    cost,
                } => {
                    let spent = Spent {
                        provider,
                        model,
                        input,
                        output,
                        cache_read,
                        cache_write,
                        cost,
                    };
                    metering::record(&thread, &spent).await;
                }
                // Nobody is watching to say yes: a subagent that would have to ask is told no.
                AgentEvent::Approval { id, .. } => {
                    asker.answer(&id, false);
                }
                _ => {}
            }
        }
    });
    let result = tokio::select! {
        run = agent.run(&mut history, &events, Thinking::Medium) => Some(run),
        () = handle.cancel.cancelled() => None,
    };
    drop(events);
    let _ = counting.await;
    let status = match result {
        None => Status::Cancelled(None),
        Some(Err(e)) => Status::Failed(e.to_string()),
        Some(Ok(())) => Status::Completed(super::comb::hand_back(
            &handle.thread,
            &handle.id,
            &last_answer(&history),
            &history,
        )),
    };
    handle.settle(status);
}

/// What the subagent last said, whole; [`super::comb::hand_back`] decides how much of it goes back at once.
fn last_answer(history: &[Message]) -> String {
    history
        .iter()
        .rev()
        .find(|m| m.role == Role::Assistant && !m.text.trim().is_empty())
        .map(|m| m.text.trim().to_owned())
        .unwrap_or_default()
}

/// `text`, no longer than a parent's context can take.
#[allow(dead_code)]
pub(super) fn cut(text: &str) -> String {
    if text.chars().count() <= MAX_OUTPUT_CHARS {
        return text.to_owned();
    }
    let cut: String = text.chars().take(MAX_OUTPUT_CHARS).collect();
    format!("{cut}\n… (the rest is left out)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_subagent_waits_when_the_limit_is_reached() {
        assert!(room_left(5, 6).is_ok());
        assert!(room_left(3, 3).is_err());
        let why = room_left(6, 6).unwrap_err();
        assert!(why.starts_with("6 subagents"), "{why}");
    }

    #[test]
    fn the_saved_limit_is_the_one_the_registry_uses() {
        set_max_active(2);
        assert_eq!(max_active(), 2);
        set_max_active(MAX_ACTIVE);
        assert_eq!(max_active(), MAX_ACTIVE);
    }

    fn handle(name: &str, done: bool) -> Arc<Handle> {
        let handle = Arc::new(Handle {
            id: name.to_owned(),
            name: name.to_owned(),
            description: String::new(),
            profile: String::new(),
            thread: "t".to_owned(),
            started: Instant::now(),
            status: Mutex::new(Status::Running),
            finished: watch::channel(false).0,
            cancel: CancellationToken::new(),
            tool_calls: AtomicU32::new(0),
            live: std::sync::atomic::AtomicBool::new(false),
        });
        if done {
            handle.finish(Status::Completed("answer".to_owned()));
        }
        handle
    }

    #[test]
    fn the_registry_keeps_the_newest_finished_subagents_and_every_running_one() {
        let mut all: Vec<_> = (0..8).map(|n| handle(&format!("done-{n}"), true)).collect();
        all.insert(2, handle("running-early", false));
        all.push(handle("running-late", false));
        prune(&mut all, 3);
        let names: Vec<_> = all.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "running-early",
                "done-5",
                "done-6",
                "done-7",
                "running-late"
            ]
        );
        prune(&mut all, 3);
        assert_eq!(all.len(), 5, "nothing more to drop");
    }

    #[test]
    fn a_name_is_lower_case_short_and_not_lead() {
        assert!(valid_name("scout-2"));
        assert!(
            !valid_name("Scout")
                && !valid_name("2scout")
                && !valid_name("lead")
                && !valid_name(&"a".repeat(33))
        );
    }

    #[test]
    fn the_answer_is_the_last_thing_the_assistant_said() {
        let history = vec![
            Message::new(Role::User, "go"),
            Message::assistant("first", Vec::new()),
            Message::assistant("", Vec::new()),
        ];
        assert_eq!(last_answer(&history), "first");
        assert_eq!(last_answer(&[]), "");
    }
}
