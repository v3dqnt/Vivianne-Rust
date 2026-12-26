//! The turn loop.

// The files in this folder are one module cut into parts: each takes the shared imports from here.
#![allow(clippy::wildcard_imports)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use futures::StreamExt;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use vivianne_core::unattended::{Unattended, Verdict};
use vivianne_core::{Message, Mode, Role, Thinking, Timing, ToolCall};
use vivianne_providers::{
    ChatEvent, ChatRequest, EventStream, Provider, ProviderError, Spent, ToolSpec,
};
use vivianne_tools::{ToolResult, Toolbox};

use crate::AgentEvent;
use crate::attempts::Attempts;
use crate::compact;
use crate::context::{self, Breakdown};
use crate::history;
use crate::repeats::Repeats;
use crate::resilience::{Chain, Failure, RetryPolicy, Rules, Stopped, Then, retry, retry_by};
use crate::sections::{Sections, order};
use crate::workspace_context::{WorkspaceContext, touched_paths};

/// Same ceiling the old app used for chats.
const DEFAULT_MAX_STEPS: usize = 100;

/// How many messages the conversation grows by before a condensing that failed is tried again.
const RETRY_SUMMARY_AFTER: usize = 20;

/// How many steps before the limit the model is told it is coming, so it can finish or say what is left.
const STEP_WARNING: usize = 5;

/// Longest the call that writes a checkpoint may take.
const SUMMARY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(40);

/// Longest the call that writes a title may take: the reply never waits for it, but a slow one is not worth keeping.
const TITLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// Most tool calls of one step that run at the same time.
const MAX_PARALLEL_TOOLS: usize = 10;

/// What a tool that was cut short tells the model, so every call it made has an answer.
const CANCELLED_TOOL: &str = "error: cancelled by the user before this finished";

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error(transparent)]
    Provider(#[from] ProviderError),
    /// The conversation could not be made durable, so nothing was sent and no tool ran (see [`Checkpoint`]).
    #[error("could not save the conversation before going on: {0}")]
    Checkpoint(String),
}

/// Makes the conversation as it stands durable. Asked before every model request and before the tools of a step run:
/// if it fails, the model is not asked and the tools do not run, so what happens in the world is never ahead of what
/// was saved. Port of the original's session checkpoint policy.
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct Checkpoint(Arc<dyn Fn(&[Message]) -> Result<(), String> + Send + Sync>);

impl Checkpoint {
    pub fn new(save: impl Fn(&[Message]) -> Result<(), String> + Send + Sync + 'static) -> Self {
        Self(Arc::new(save))
    }
}

impl std::fmt::Debug for Checkpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Checkpoint")
    }
}

/// One place a request can go: a provider (which holds its own key) and a model on it.
#[derive(Clone)]
pub struct Target {
    pub provider: Arc<dyn Provider>,
    pub model: String,
}

impl Target {
    #[must_use]
    pub fn new(provider: Arc<dyn Provider>, model: &str) -> Self {
        Self {
            provider,
            model: model.to_owned(),
        }
    }

    /// `provider/model`, for telling the user.
    #[must_use]
    pub fn name(&self) -> String {
        format!("{}/{}", self.provider.id(), self.model)
    }
}

impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Target")
            .field("provider", &self.provider.id())
            .field("model", &self.model)
            .finish()
    }
}

#[derive(Debug)]
pub struct Agent {
    /// The chosen model first, then fallbacks (other models, or the same model on another key).
    targets: Vec<Target>,
    /// A cheaper model for the work nobody reads as it comes (a title, a summary of old history), tried before the
    /// chosen one.
    helper: std::sync::Mutex<Option<Target>>,
    /// What the profiler made of the run's request: its profile hides tools that cannot help.
    profile: std::sync::Mutex<Option<crate::profiler::Profile>>,
    chain: Chain,
    system: Option<String>,
    tools: Toolbox,
    max_steps: usize,
    retry: RetryPolicy,
    /// What to do about each kind of failure. Without it, the policy above and the fallbacks in order.
    rules: Option<Rules>,
    /// What the agent is for right now. Set through [`Agent::set_mode`]; read at every step, so a change takes
    /// effect on the next model call.
    mode: Mutex<Mode>,
    /// Tool calls waiting for the user's yes or no, by call id.
    asking: Mutex<HashMap<String, oneshot::Sender<bool>>>,
    gate: Option<std::sync::Arc<dyn Gate>>,
    delegated: std::sync::atomic::AtomicBool,
    /// A delegated job that also asks for what such a job would do unasked.
    asks_all: std::sync::atomic::AtomicBool,
    /// The folder a job of its own is held to (`vivianne_core::held`).
    held_to: Option<std::path::PathBuf>,
    each_time: Mutex<std::collections::HashSet<String>>,
    /// Where the `ask` tool's questions wait for the person; `None` when nobody can be asked.
    questions: Option<vivianne_interaction::Broker>,
    /// The advisor, when one is on for this thread.
    advisory: Option<Arc<crate::advisor::Advisory>>,
    /// The LLM council, when one is on for this thread: a different module from the advisor above (see
    /// `crate::council`), shown finished work rather than consulted mid-task.
    council: Option<Arc<crate::council::Council>>,
    /// How many tokens the chosen model can hold, 0 when its provider does not say.
    window: AtomicU32,
    /// How long the conversation was when condensing it last failed; 0 when it has not. Asking again at once would
    /// wait out the same timeouts at every step.
    summary_failed_at: AtomicUsize,
    /// What is added to the conversation before each model call: instruction files, the clock, the terminal's place.
    workspace: Option<WorkspaceContext>,
    /// Set for a bot: what it may do with nobody watching (see [`Agent::with_unattended`]).
    unattended: Option<Arc<Mutex<Unattended>>>,
    /// Asked about a call that would run unasked (see `hazard`).
    hazard: hazard::Judge,
    /// What each run changed, per file, when asked for.
    changes: Option<Arc<crate::changes::Recorder>>,
    /// Where every change this agent makes is kept.
    edits: Option<crate::edits::Recording>,
    /// Longest a tool call may run when the tool names no limit of its own; `None` leaves it to the tool.
    tool_timeout: Option<std::time::Duration>,
    /// Runs on every tool result before the model sees it.
    result_filter: Option<ResultFilter>,
    /// Prompt sections a caller added or replaced, by name.
    sections: Mutex<Sections>,
    /// Where the conversation is made durable mid-run, when something wants that.
    checkpoint: Mutex<Option<Checkpoint>>,
    /// Messages sent while a run is going, added before its next model call.
    inbox: Inbox,
    /// Runs a surface started on its own since the person last said something.
    wakes: AtomicU32,
    /// The conversation this agent answers, for the tools that need to know who calls.
    thread: Mutex<Option<String>>,
    /// The message the last such run was started with.
    woke_with: Mutex<String>,
    /// Puts the end of a background job in the inbox, while this agent lives.
    _notices: vivianne_tools::jobs::Subscription,
    /// Asked for a block of standing context (core memory) at the start of every run.
    context_source: Option<ContextSource>,
    context: Mutex<Option<String>>,
    /// Told what leaves the conversation when it is condensed.
    condensed: Option<crate::Condensed>,
    /// Where attached images and files are kept. Without it a message's attachments are not sent.
    attachments: Option<Arc<vivianne_attachments::Store>>,
    /// Whether a model takes pictures; without it every model is taken to.
    vision: Option<crate::attachments::Vision>,
}

/// Changes a tool's result after it ran and before the model sees it (to redact, to cut, to annotate).
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct ResultFilter(Arc<dyn Fn(&ToolCall, ToolResult) -> ToolResult + Send + Sync>);

impl ResultFilter {
    pub fn new(
        filter: impl Fn(&ToolCall, ToolResult) -> ToolResult + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(filter))
    }
}

impl std::fmt::Debug for ResultFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ResultFilter")
    }
}

/// Something that can say what the agent should always know, read at the start of every run.
#[derive(Clone)]
pub struct ContextSource(
    Arc<dyn Fn() -> futures::future::BoxFuture<'static, Option<String>> + Send + Sync>,
);

impl ContextSource {
    pub fn new(
        source: impl Fn() -> futures::future::BoxFuture<'static, Option<String>> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(source))
    }
}

impl std::fmt::Debug for ContextSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ContextSource")
    }
}

/// The first thing a stream said, and the rest of it.
struct Opened {
    first: Option<ChatEvent>,
    rest: EventStream,
    /// When the request went out, and when the first event came back.
    asked: std::time::Instant,
    answered: std::time::Instant,
}

/// How many runs in a row background jobs may start without the person.
const MAX_WAKES: u32 = 10;

/// Stops the thread's subagents when dropped, unless disarmed.
struct StopsSubagents(Option<String>);

impl Drop for StopsSubagents {
    fn drop(&mut self) {
        if let Some(thread) = &self.0 {
            crate::orchestration::stop_all(thread, "the turn was stopped");
        }
    }
}

type Inbox = Arc<Mutex<std::collections::VecDeque<String>>>;

mod approvals;
mod background;
mod builder;
mod failover;
mod gate;
pub use gate::{Gate, Judged};
mod hazard;
mod prompt;
mod run_loop;
mod steering;
#[cfg(test)]
mod tests;
mod tools;

pub use approvals::approval_title;
pub(crate) use failover::ProviderCounsel;
use failover::{collect, nudge, open, send, unique_ids, usage_event};
#[cfg(test)]
use tools::unknown_tool;
