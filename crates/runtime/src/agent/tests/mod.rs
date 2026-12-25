//! The agent loop's tests, by what they check.

use super::*;

mod ask;
mod basics;
mod context;
mod edits;
mod failover;
mod hazard;
mod steering;
mod tools;
mod unattended;
use async_trait::async_trait;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use vivianne_core::Role;
use vivianne_tools::Tool;

use crate::resilience::Rule;

const RATE_LIMIT: &str = "429 Too Many Requests: rate limit exceeded";

const ONE_SECOND: Duration = Duration::from_secs(1);

/// One scripted answer to one call.
enum Reply {
    Events(Vec<ChatEvent>),
    /// The call itself fails.
    Refuse(&'static str),
    /// The stream opens and its first item is a failure.
    FailFirst(&'static str),
}

/// Replays one scripted reply per call and records the requests it saw.
struct Scripted {
    name: &'static str,
    replies: Mutex<VecDeque<Reply>>,
    seen: Mutex<Vec<ChatRequest>>,
}

impl Scripted {
    fn named(name: &'static str, replies: Vec<Reply>) -> Arc<Self> {
        Arc::new(Self {
            name,
            replies: Mutex::new(replies.into()),
            seen: Mutex::default(),
        })
    }

    fn new(replies: Vec<Vec<ChatEvent>>) -> Arc<Self> {
        Self::named("scripted", replies.into_iter().map(Reply::Events).collect())
    }

    fn calls(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

#[async_trait]
impl Provider for Scripted {
    fn id(&self) -> &str {
        self.name
    }
    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        self.seen.lock().unwrap().push(request.clone());
        let reply = self
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Reply::Events(vec![ChatEvent::Done]));
        match reply {
            Reply::Events(events) => {
                Ok(Box::pin(futures::stream::iter(events.into_iter().map(Ok))))
            }
            Reply::Refuse(why) => Err(ProviderError::Failed(why.to_owned())),
            Reply::FailFirst(why) => Ok(Box::pin(futures::stream::iter([Err(
                ProviderError::Failed(why.to_owned()),
            )]))),
        }
    }
}

struct Echo;

#[async_trait]
impl Tool for Echo {
    fn name(&self) -> &'static str {
        "echo"
    }
    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        ToolResult {
            content: args["say"].as_str().unwrap_or_default().to_owned(),
            is_error: false,
            details: None,
        }
    }
}

/// Never finishes, like a command that hangs.
struct Hang;

#[async_trait]
impl Tool for Hang {
    fn name(&self) -> &'static str {
        "hang"
    }
    async fn execute(&self, _args: &Value, _cwd: &str) -> ToolResult {
        std::future::pending().await
    }
}

fn call(id: &str, tool: &str) -> ChatEvent {
    ChatEvent::ToolCall(ToolCall {
        id: id.into(),
        name: tool.into(),
        args: json!({"say": "pong"}),
    })
}

fn toolbox() -> Toolbox {
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Echo);
    tools.add(Hang);
    tools
}

fn agent(provider: Arc<Scripted>) -> Agent {
    Agent::new(provider, "m", None, toolbox())
}

async fn drain(mut rx: UnboundedReceiver<AgentEvent>) -> Vec<AgentEvent> {
    let mut seen = Vec::new();
    while let Some(e) = rx.recv().await {
        seen.push(e);
    }
    seen
}

fn user(text: &str) -> Vec<Message> {
    vec![Message::new(Role::User, text)]
}

fn spent(input: u64, cost: Option<f64>) -> Spent {
    Spent {
        provider: "p".into(),
        model: "m".into(),
        input,
        output: 10,
        cache_read: 0,
        cache_write: 0,
        cost,
    }
}

/// A conversation of `n` messages of about 100 tokens each, ending on the user's turn.
fn long_history(n: usize) -> Vec<Message> {
    (0..n)
        .map(|i| {
            Message::new(
                if i % 2 == 0 {
                    Role::User
                } else {
                    Role::Assistant
                },
                "x".repeat(400),
            )
        })
        .collect()
}

fn said(text: &str) -> Vec<ChatEvent> {
    vec![ChatEvent::Text(text.to_owned()), ChatEvent::Done]
}

/// Writes `content` to `path` inside its folder, like the real `write` tool.
struct Writer(std::path::PathBuf);

#[async_trait]
impl Tool for Writer {
    fn name(&self) -> &'static str {
        "write"
    }
    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let path = self.0.join(args["path"].as_str().unwrap_or_default());
        let ok = std::fs::write(path, args["content"].as_str().unwrap_or_default()).is_ok();
        ToolResult {
            content: "written".into(),
            is_error: !ok,
            details: None,
        }
    }
}

/// Records when its calls start and end, and how many overlapped.
struct Probe {
    name: &'static str,
    log: Arc<Mutex<Vec<String>>>,
    active: Arc<std::sync::atomic::AtomicUsize>,
    most: Arc<std::sync::atomic::AtomicUsize>,
}

#[async_trait]
impl Tool for Probe {
    fn name(&self) -> &str {
        self.name
    }
    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        use std::sync::atomic::Ordering;
        let id = args["id"].as_str().unwrap_or_default().to_owned();
        self.log.lock().unwrap().push(format!("start:{id}"));
        let now = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(60)).await;
        self.active.fetch_sub(1, Ordering::SeqCst);
        self.log.lock().unwrap().push(format!("end:{id}"));
        ToolResult {
            content: format!("done {id}"),
            is_error: false,
            details: None,
        }
    }
}

fn probe_call(id: &str, tool: &str) -> ChatEvent {
    ChatEvent::ToolCall(ToolCall {
        id: id.into(),
        name: tool.into(),
        args: json!({ "id": id, "path": id, "content": "" }),
    })
}

/// A tool that declares what it needs, so its arguments can be checked.
struct Strict(Arc<Mutex<usize>>);

#[async_trait]
impl Tool for Strict {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        "strict"
    }
    fn definition(&self) -> Option<Value> {
        Some(json!({
            "name": "strict",
            "description": "needs a count",
            "parameters": { "type": "object", "properties": { "count": { "type": "integer" } }, "required": ["count"] }
        }))
    }
    async fn execute(&self, _args: &Value, _cwd: &str) -> ToolResult {
        *self.0.lock().unwrap() += 1;
        ToolResult {
            content: "ran".into(),
            is_error: false,
            details: None,
        }
    }
}

/// Takes its time, then answers.
struct Sleepy(&'static str, Option<Duration>, Duration);

#[async_trait]
impl Tool for Sleepy {
    fn name(&self) -> &str {
        self.0
    }
    fn timeout(&self) -> Option<Duration> {
        self.1
    }
    fn definition(&self) -> Option<Value> {
        Some(
            json!({ "name": self.0, "description": "waits", "parameters": { "type": "object", "properties": {} } }),
        )
    }
    async fn execute(&self, _args: &Value, _cwd: &str) -> ToolResult {
        tokio::time::sleep(self.2).await;
        ToolResult {
            content: "finished".into(),
            is_error: false,
            details: None,
        }
    }
}

fn bare_call(id: &str, tool: &str) -> ChatEvent {
    ChatEvent::ToolCall(ToolCall {
        id: id.into(),
        name: tool.into(),
        args: json!({}),
    })
}

async fn run_with(agent: Agent, history: &mut Vec<Message>) {
    let (tx, _rx) = unbounded_channel();
    agent
        .run(history, &tx, Thinking::default())
        .await
        .expect("runs");
}

fn tool_answers(history: &[Message]) -> Vec<String> {
    history
        .iter()
        .filter(|m| m.role == Role::Tool)
        .map(|m| m.text.clone())
        .collect()
}

/// Steers its agent while it is answering, as a person typing during a reply would.
struct Interrupting {
    agent: Arc<std::sync::OnceLock<Arc<Agent>>>,
    inner: Arc<Scripted>,
}

#[async_trait]
impl Provider for Interrupting {
    #[allow(clippy::unnecessary_literal_bound)]
    fn id(&self) -> &str {
        "interrupting"
    }
    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        if self.inner.calls() == 0
            && let Some(agent) = self.agent.get()
        {
            agent.steer("wait, also this");
        }
        self.inner.stream(request).await
    }
}

/// A coding agent that works until it is stopped.
struct Waiting;

#[async_trait]
impl crate::orchestration::CodingAgents for Waiting {
    async fn run(
        &self,
        _thread: &str,
        _job: &crate::orchestration::CodingJob,
        _events: &tokio::sync::mpsc::UnboundedSender<vivianne_providers::acp::AcpEvent>,
        cancel: &CancellationToken,
    ) -> Result<vivianne_providers::acp::TurnEnd, String> {
        cancel.cancelled().await;
        Ok(vivianne_providers::acp::TurnEnd {
            outcome: vivianne_providers::acp::Outcome::Stopped,
            reply: String::new(),
        })
    }
}

fn rules_for(overloaded: Rule, timeout: Rule) -> Rules {
    let stop = || Rule {
        retries: 0,
        wait: Duration::from_secs(1),
        then: Then::Stop,
    };
    Rules::new([overloaded, stop(), timeout, stop(), stop(), stop()])
}

/// Stands in for the memory tool.
struct Remember;

#[async_trait]
impl Tool for Remember {
    fn name(&self) -> &'static str {
        "remember"
    }
    async fn execute(&self, _args: &Value, _cwd: &str) -> ToolResult {
        ToolResult {
            content: "Remembered".to_owned(),
            is_error: false,
            details: None,
        }
    }
}
