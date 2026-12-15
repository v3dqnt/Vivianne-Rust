//! A running agent: a child process speaking JSON-RPC 2.0, one message per line over stdio.
//!
//! The connection is generic over its pipes so a test can run an agent inside the process (see `tests`).

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot, watch};

use super::accounts;
use super::info::{self, SessionInfo};
use super::local::NpxCache;
use super::own_tools::{Bridge, Http, SERVER_NAME, serve};
use super::permission::cancelled_outcome;
use super::registry::{Harness, mark_ready};

mod spawn;
pub(crate) use spawn::*;

/// The newest version of the agent protocol Vivianne speaks: v2.
const PROTOCOL_VERSION: u64 = 2;
/// The oldest it still speaks: v1 agents keep working, on v1's shapes.
const OLDEST_PROTOCOL_VERSION: u64 = 1;
/// `auth_required`: sign in, then ask again.
const AUTH_REQUIRED: i64 = -32000;
/// `unsupported_protocol_version`: the agent names the versions it does speak in `data`.
const UNSUPPORTED_VERSION: i64 = -32022;
/// An installed agent answers `initialize` at once; one still to be fetched through npx may take minutes.
const INITIALIZE_INSTALLED: Duration = Duration::from_secs(30);
const INITIALIZE_FETCHING: Duration = Duration::from_mins(4);
/// How long a turn gets after Stop to end itself before its process tree is ended.
pub(super) const STOP_KILL_AFTER: Duration = Duration::from_secs(5);
/// How much of the agent's stderr is kept to explain a failure.
const STDERR_TAIL_CHARS: usize = 4096;
/// How long `auth_state_soon` waits for the agent's word on its sign-in: this many looks, this far apart.
const AUTH_STATE_LOOKS: u32 = 20;
const AUTH_STATE_LOOK_EVERY: Duration = Duration::from_millis(50);
const TRACE_LINES: usize = 400;
const TRACE_LINE_CHARS: usize = 1500;

// ── What happened, for finding out why one is stuck ─────────────────────────

/// The last lines of traffic with any agent: what we sent, what it wrote on stdout and stderr, and the stages
/// of a turn.
static TRACE: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

pub(super) fn trace(who: &str, line: impl AsRef<str>) {
    let short: String = line.as_ref().chars().take(TRACE_LINE_CHARS).collect();
    let mut lines = TRACE.lock().unwrap_or_else(PoisonError::into_inner);
    if lines.len() >= TRACE_LINES {
        lines.pop_front();
    }
    lines.push_back(format!("{} [{who}] {short}", clock()));
}

/// The trace so far, oldest first.
#[must_use]
pub fn trace_lines() -> Vec<String> {
    TRACE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .cloned()
        .collect()
}

/// The time of day (UTC) as `hh:mm:ss`.
fn clock() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        % 86_400;
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// A command that opens no console window (on Windows a console program started from a windowed app gets a
/// console of its own).
pub(super) fn quiet(program: impl AsRef<std::ffi::OsStr>) -> tokio::process::Command {
    #[allow(unused_mut)]
    let mut command = tokio::process::Command::new(program);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    command
}

// ── Errors ──────────────────────────────────────────────────────────────────

/// A JSON-RPC error answer, kept as its parts: callers act on `code` (`-32000` asks for a sign-in, `-32022`
/// names the versions the agent does speak) and show `message`. A failure that never got an answer has code 0.
#[derive(Debug, Clone)]
pub(super) struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Value,
}

impl RpcError {
    /// A failure with no answer behind it: the pipe closed, a timeout, a bad frame.
    pub fn transport(message: impl Into<String>) -> Self {
        Self {
            code: 0,
            message: message.into(),
            data: Value::Null,
        }
    }

    /// Whether the agent is saying it needs a sign-in before it will go on.
    pub fn is_auth_required(&self) -> bool {
        self.code == AUTH_REQUIRED
    }
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.code == 0 {
            f.write_str(&self.message)
        } else {
            write!(f, "{} (code {})", self.message, self.code)
        }
    }
}

impl From<String> for RpcError {
    fn from(message: String) -> Self {
        Self::transport(message)
    }
}

// ── The connection ──────────────────────────────────────────────────────────

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, RpcError>>>>>;

/// What the agent sends while a prompt runs: its updates, and its requests for permission and for answers
/// to a form.
#[derive(Debug)]
pub(super) enum Incoming {
    Update(Value),
    Permission { id: Value, params: Value },
    Elicitation { id: Value },
}

pub(super) type Sink = Arc<Mutex<Option<mpsc::UnboundedSender<Incoming>>>>;

/// Ends the agent's whole process tree when the connection is dropped: `npx` and `.cmd` shims start the real
/// agent as a grandchild, which `kill_on_drop` alone would leave running.
pub(super) struct TreeKillOnDrop {
    pub pid: Option<u32>,
}

impl Drop for TreeKillOnDrop {
    fn drop(&mut self) {
        let Some(pid) = self.pid.take() else { return };
        kill_tree_now(pid);
    }
}

/// Ends a process and everything it started, without waiting.
fn kill_tree_now(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/F", "/T"])
            .creation_flags(0x0800_0000)
            // A process that had already ended is no news: nothing is printed into the user's terminal.
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("kill")
            .args(["-KILL", &format!("-{pid}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// Ends a process and everything it started, and waits for that to be done.
pub(super) async fn kill_tree(pid: u32) {
    #[cfg(windows)]
    {
        let _ = quiet("taskkill")
            .args(["/PID", &pid.to_string(), "/F", "/T"])
            .output()
            .await;
    }
    #[cfg(not(windows))]
    {
        let _ = quiet("kill")
            .args(["-KILL", &format!("-{pid}")])
            .output()
            .await;
    }
}

pub(super) struct Conn {
    stdin: tokio::sync::Mutex<Box<dyn AsyncWrite + Unpin + Send>>,
    pending: Pending,
    next: AtomicU64,
    /// Where updates go while a prompt runs.
    pub sink: Sink,
    pub alive: Arc<AtomicBool>,
    pub session: tokio::sync::Mutex<Option<String>>,
    /// The protocol version agreed in `initialize`: 0 until it answers.
    version: AtomicU64,
    /// What it said it can do, in its answer to `initialize`.
    caps: OnceLock<Value>,
    /// How many of the thread's messages its session has been told about.
    pub seen: AtomicUsize,
    /// The session's running cost as it last reported it, to take a turn's share from.
    pub cost: Mutex<f64>,
    /// What each mode option was, by session and option, before Vivianne first changed it.
    pub modes_before: Mutex<HashMap<(String, String), String>>,
    /// What the agent has told us about the session: its commands, mode, options and title.
    pub info: Mutex<SessionInfo>,
    /// The agent's id, for what it reports about its own account.
    pub agent: OnceLock<String>,
    /// What the agent last said about being signed in (`auth/status_update`'s `state`), when it says.
    pub auth_state: Mutex<Option<String>>,
    /// The process, when there is one. A test agent has none.
    _child: tokio::sync::Mutex<Option<tokio::process::Child>>,
    tree: TreeKillOnDrop,
    /// The end of what it wrote on stderr, kept to explain a failure.
    stderr: Mutex<String>,
    /// Flips to `true` when its stderr reaches EOF, so a failure can wait for the last lines.
    pub stderr_done: watch::Sender<bool>,
    /// How long after Stop the turn gets before its process tree is ended; a field so a test can shorten it.
    pub stop_kill_after: AtomicU64,
    /// Vivianne's own tools as an MCP server on this connection (see `own_tools`).
    pub mcp: Arc<Bridge>,
    /// The local endpoint for it, for an agent that reaches MCP over HTTP rather than over this connection.
    pub mcp_http: tokio::sync::Mutex<Option<Http>>,
    /// What the agent was last told about where it runs, so it is said again only when it changes.
    pub told: Mutex<Option<String>>,
}

impl Conn {
    async fn write(&self, msg: &Value) -> Result<(), String> {
        let mut line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
        line.push('\n');
        let mut stdin = self.stdin.lock().await;
        stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|e| format!("the agent stopped listening: {e}"))?;
        stdin.flush().await.map_err(|e| e.to_string())
    }

    pub async fn request(
        &self,
        method: &str,
        params: Value,
        timeout: Option<Duration>,
    ) -> Result<Value, RpcError> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        trace("harness", format!("-> {method} #{id}"));
        let (tx, rx) = oneshot::channel();
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, tx);
        let sent = self
            .write(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await;
        if let Err(why) = sent {
            self.pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&id);
            return Err(why.into());
        }
        let answer = match timeout {
            Some(limit) => {
                let Ok(answer) = tokio::time::timeout(limit, rx).await else {
                    // Nothing will wait for this answer now, so its slot must not stay.
                    self.pending
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .remove(&id);
                    return Err(RpcError::transport(format!(
                        "the agent didn't answer {method} in {}s",
                        limit.as_secs()
                    )));
                };
                answer
            }
            None => rx.await,
        };
        answer.map_err(|_| RpcError::transport("the agent exited"))?
    }

    pub async fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        self.write(&json!({ "jsonrpc": "2.0", "method": method, "params": params }))
            .await
    }

    pub async fn reply(&self, id: Value, result: Value) -> Result<(), String> {
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "result": result }))
            .await
    }

    async fn refuse(&self, id: Value, method: &str) -> Result<(), String> {
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("{method} isn't supported") } })).await
    }

    /// The version the agent agreed to in `initialize`; 0 before it answers.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::SeqCst)
    }

    pub fn speaks_v2(&self) -> bool {
        self.version() >= 2
    }

    /// The agent's answer to `initialize`.
    pub fn caps(&self) -> Value {
        self.caps.get().cloned().unwrap_or(Value::Null)
    }

    /// Whether the agent advertises the capability at `path`. Every capability is an object read by presence
    /// (`{}` is support) or, where a version spells one as a boolean, `true`.
    pub fn flag(&self, path: &str) -> bool {
        self.caps
            .get()
            .and_then(|c| c.pointer(path))
            .is_some_and(|v| v.is_object() || v.as_bool() == Some(true))
    }

    /// A capability whose home moved between versions.
    pub fn cap(&self, v2: &str, v1: &str) -> bool {
        self.flag(if self.speaks_v2() { v2 } else { v1 })
    }

    /// v1 makes stdio the baseline every agent must support; v2 makes it opt-in.
    pub fn takes_stdio_mcp(&self) -> bool {
        !self.speaks_v2() || self.flag("/capabilities/session/mcp/stdio")
    }

    pub fn takes_http_mcp(&self) -> bool {
        self.cap(
            "/capabilities/session/mcp/http",
            "/agentCapabilities/mcpCapabilities/http",
        )
    }

    /// MCP over ACP: the agent talks to a server through this connection (`mcp/connect`, `mcp/message`). A v2 feature.
    pub fn takes_acp_mcp(&self) -> bool {
        self.speaks_v2() && self.flag("/capabilities/session/mcp/acp")
    }

    /// Answers one `mcp/*` request from the agent: Vivianne's tools as an MCP server on this connection. Works
    /// outside a turn too (the agent lists its tools when the session opens); a call is refused unless a turn is
    /// running.
    pub async fn answer_mcp(self: Arc<Self>, id: Value, method: String, params: Value) {
        let answer: Result<Value, (i64, String)> = match method.as_str() {
            "mcp/connect"
                if params.get("serverId").and_then(Value::as_str) == Some(SERVER_NAME) =>
            {
                Ok(
                    json!({ "connectionId": format!("{SERVER_NAME}-{}", self.next.fetch_add(1, Ordering::SeqCst)) }),
                )
            }
            "mcp/connect" => Err((-32602, "no such MCP server".into())),
            "mcp/disconnect" => Ok(json!({})),
            "mcp/message" => match params.get("method").and_then(Value::as_str) {
                Some(inner) => {
                    self.mcp
                        .request(inner, params.get("params").unwrap_or(&Value::Null))
                        .await
                }
                None => Err((-32602, "no method".into())),
            },
            other => Err((-32601, format!("{other} isn't supported"))),
        };
        let _ = match answer {
            Ok(result) => self.reply(id, result).await,
            Err((code, message)) => self.write(&json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })).await,
        };
    }

    /// Vivianne's own tools as an MCP server entry for `session/new`, in the way this agent can reach it: a local
    /// HTTP endpoint behind a token when it takes that, else over ACP, else not at all.
    ///
    /// HTTP comes first because what is served over ACP here is the binding from before MCP 2026-07-28: the Codex
    /// and Claude adapters re-serve an `acp` server to their own tool client as a 2026-07-28 endpoint, which
    /// refused it with a 400. Over HTTP the client talks to Vivianne's server itself.
    #[allow(clippy::semicolon_if_nothing_returned)]
    pub async fn own_mcp_server(&self) -> Option<Value> {
        if self.takes_http_mcp() {
            let mut http = self.mcp_http.lock().await;
            if http.is_none() {
                *http = serve(self.mcp.clone())
                    .await
                    .map_err(|e| {
                        trace(
                            "harness",
                            format!("couldn't open the endpoint for Vivianne's tools: {e}"),
                        )
                    })
                    .ok();
            }
            let open = http.as_ref()?;
            return Some(
                json!({ "type": "http", "name": SERVER_NAME, "url": open.url, "headers": [{ "name": "Authorization", "value": format!("Bearer {}", open.token) }] }),
            );
        }
        self.takes_acp_mcp()
            .then(|| json!({ "type": "acp", "name": SERVER_NAME, "serverId": SERVER_NAME }))
    }

    pub fn takes_images(&self) -> bool {
        self.cap(
            "/capabilities/session/prompt/image",
            "/agentCapabilities/promptCapabilities/image",
        )
    }

    /// The agent's process id, when it runs as one.
    pub fn pid(&self) -> Option<u32> {
        self.tree.pid
    }

    /// Keeps the newest of what it wrote on stderr, up to `STDERR_TAIL_CHARS` characters: the last lines are
    /// what explain a failure.
    fn remember_stderr(&self, line: &str) {
        let mut tail = self.stderr.lock().unwrap_or_else(PoisonError::into_inner);
        tail.push_str(line);
        tail.push('\n');
        let chars = tail.chars().count();
        if chars > STDERR_TAIL_CHARS {
            *tail = tail.chars().skip(chars - STDERR_TAIL_CHARS).collect();
        }
    }

    #[cfg(test)]
    pub fn remember_for_test(&self, line: &str) {
        self.remember_stderr(line);
    }

    /// What the agent said about being signed in, waiting a moment for it if it has not said yet.
    pub async fn auth_state_soon(&self) -> Option<String> {
        for _ in 0..AUTH_STATE_LOOKS {
            if let Some(state) = self
                .auth_state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
            {
                return Some(state);
            }
            tokio::time::sleep(AUTH_STATE_LOOK_EVERY).await;
        }
        None
    }

    pub fn stderr_tail(&self) -> String {
        self.stderr
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Whether the agent's process is still there.
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
#[path = "conn_testing.rs"]
pub(super) mod testing;

#[cfg(test)]
#[path = "conn_tests.rs"]
mod tests;
