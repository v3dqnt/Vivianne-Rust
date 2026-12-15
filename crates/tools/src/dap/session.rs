//! A debug session: one adapter, one program being debugged, and what is known about it (where it is stopped, its breakpoints, what it printed).
//!
//! Kept per Vivianne thread, not for the whole app: two threads debugging at once each have their own.
//!
//! The order of the start is the one DAP asks for, and it matters: `initialize`, then `launch` (not waited for: adapters answer it only after
//! `configurationDone`), then the adapter's `initialized` event, then the breakpoints, then `configurationDone`. The program starts running at
//! `configurationDone`, so a breakpoint set after it can be run past. A launch therefore takes its first breakpoints as an argument, and the
//! adapter is asked to stop at the program's start so the agent can set more before anything runs.
//!
//! Everything the adapter reports on its own (a stop, an exit, output, a breakpoint that was verified late) is applied to the state as it
//! arrives; a tool call that waits for the program waits on that state, so a stop that comes after a timeout is not lost.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex as StdMutex, Weak};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tokio::sync::{mpsc, watch};

use super::client::{AdapterEvent, DapClient, DapError, REQUEST_TIMEOUT};

mod events;
mod startup;
mod breakpoints;
mod stepping;
mod children;
mod advanced;
mod registry;
pub use registry::*;

/// What the output buffer holds at most; the oldest is dropped.
const OUTPUT_CAP: usize = 128 * 1024;
const INITIALIZED_WAIT: Duration = Duration::from_secs(10);
const INITIAL_STOP_WAIT: Duration = Duration::from_secs(5);
const FRAME_WAIT: Duration = Duration::from_secs(5);
/// The most frames, and the most variables, one call returns.
pub const MAX_FRAMES: i64 = 100;
pub const MAX_VARIABLES: i64 = 200;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Status {
    Launching,
    Running,
    Stopped,
    Terminated,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub id: i64,
    pub name: String,
    pub path: Option<String>,
    pub line: i64,
    pub column: i64,
    /// The instruction the frame is at, for disassembly and instruction breakpoints (adapters that have one).
    pub ip: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    pub thread_id: i64,
    pub reason: String,
    pub text: Option<String>,
    /// The top frame, fetched when the stop is reported to the agent.
    pub frame: Option<Frame>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Breakpoint {
    /// The line it was asked for.
    pub line: u32,
    pub condition: Option<String>,
    /// Stop only on this many hits (`> 5`, `== 3`, `5`), as the adapter reads it.
    pub hit_condition: Option<String>,
    /// A log point: print this (with `{expression}` parts) instead of stopping.
    pub log_message: Option<String>,
    pub id: Option<i64>,
    pub verified: bool,
    pub message: Option<String>,
    /// Where the adapter put it, when that is not where it was asked.
    pub actual_line: Option<u32>,
}

impl Breakpoint {
    pub fn new(line: u32, condition: Option<String>) -> Self {
        Breakpoint { line, condition, hit_condition: None, log_message: None, id: None, verified: false, message: None, actual_line: None }
    }

    /// The `SourceBreakpoint` the adapter is sent.
    fn item(&self) -> Value {
        let mut v = json!({ "line": self.line });
        if let Some(c) = &self.condition {
            v["condition"] = json!(c);
        }
        if let Some(h) = &self.hit_condition {
            v["hitCondition"] = json!(h);
        }
        if let Some(l) = &self.log_message {
            v["logMessage"] = json!(l);
        }
        v
    }
}

/// What a source breakpoint may carry beyond its line.
#[derive(Debug, Clone, Default)]
pub struct BpOpts {
    pub condition: Option<String>,
    pub hit_condition: Option<String>,
    pub log_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InstructionBreakpoint {
    pub reference: String,
    pub offset: Option<i64>,
    pub condition: Option<String>,
    pub hit_condition: Option<String>,
    pub id: Option<i64>,
    pub verified: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DataBreakpoint {
    pub data_id: String,
    pub access_type: Option<String>,
    pub condition: Option<String>,
    pub hit_condition: Option<String>,
    pub id: Option<i64>,
    pub verified: bool,
    pub message: Option<String>,
}

/// What the adapter says about watching one variable.
#[derive(Debug, Clone, PartialEq)]
pub struct DataInfo {
    pub data_id: Option<String>,
    pub description: String,
    pub access_types: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExceptionInfo {
    pub id: String,
    pub description: Option<String>,
    pub break_mode: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub id: String,
    pub name: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Instruction {
    pub address: String,
    pub bytes: Option<String>,
    pub text: String,
    pub symbol: Option<String>,
    pub location: Option<String>,
}

/// What stepping may be told beyond which way.
#[derive(Debug, Clone, Default)]
pub struct StepOpts {
    /// `statement`, `line` or `instruction`.
    pub granularity: Option<String>,
    /// Run or step only the thread that stopped.
    pub single_thread: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionBreakpoint {
    pub name: String,
    pub condition: Option<String>,
    pub id: Option<i64>,
    pub verified: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Stopped(Stop),
    Exited { code: Option<i64> },
    /// The program is still running: the wait ended, not the program.
    StillRunning,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scope {
    pub name: String,
    pub reference: i64,
    pub expensive: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    pub name: String,
    pub value: String,
    pub kind: Option<String>,
    pub reference: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Evaluated {
    pub result: String,
    pub kind: Option<String>,
    pub reference: i64,
}

#[derive(Default)]
struct Output {
    chunks: std::collections::VecDeque<String>,
    bytes: usize,
    truncated: bool,
}

impl Output {
    fn push(&mut self, text: &str) {
        self.bytes += text.len();
        self.chunks.push_back(text.to_string());
        while self.bytes > OUTPUT_CAP && self.chunks.len() > 1 {
            if let Some(old) = self.chunks.pop_front() {
                self.bytes -= old.len();
                self.truncated = true;
            }
        }
        // One chunk alone over the cap: keep its end.
        if self.bytes > OUTPUT_CAP {
            if let Some(only) = self.chunks.pop_front() {
                let start = (only.len() - OUTPUT_CAP..only.len()).find(|i| only.is_char_boundary(*i)).unwrap_or(only.len());
                self.bytes = only.len() - start;
                self.chunks.push_back(only[start..].to_string());
                self.truncated = true;
            }
        }
    }

    fn text(&self) -> String {
        let body: String = self.chunks.iter().map(|c| c.as_str()).collect();
        if self.truncated {
            format!("[earlier output dropped]\n{body}")
        } else {
            body
        }
    }
}

struct State {
    status: Status,
    stop: Option<Stop>,
    threads: Vec<(i64, String)>,
    breakpoints: BTreeMap<String, Vec<Breakpoint>>,
    functions: Vec<FunctionBreakpoint>,
    instructions: Vec<InstructionBreakpoint>,
    data: Vec<DataBreakpoint>,
    /// The exception filters last asked for, so a child session starts with them too.
    exception_filters: Vec<String>,
    output: Output,
    exit_code: Option<i64>,
    initialized: bool,
    /// Why the session ended, when the adapter went away.
    end_note: Option<String>,
}

/// What a session is started with.
pub struct StartSpec {
    pub id: String,
    pub adapter: String,
    /// Whether the adapter asks for child sessions (js-debug).
    pub children: bool,
    /// What is debugged: the program, or what it is attached to.
    pub program: String,
    pub cwd: String,
    /// `launch` or `attach`.
    pub request: &'static str,
    pub request_arguments: Value,
    pub breakpoints: Vec<(String, u32, Option<String>)>,
    /// Asks the user before anything the adapter requests of the client runs. `None`: such requests are refused.
    pub approver: Option<Approver>,
}

/// Asks the user whether something the adapter wants run on its own say-so may be; answers `true` when allowed.
pub type Approver = Arc<dyn Fn(String) -> futures::future::BoxFuture<'static, bool> + Send + Sync>;

/// A program the adapter had Vivianne run: its process tree ends when this is dropped.
struct Terminal {
    /// Dropping it ends the program and everything it started.
    _child: vivianne_sandbox::spawn::Handle,
}

pub struct Session {
    pub id: String,
    pub adapter: String,
    pub program: String,
    pub cwd: String,
    /// The connection the adapter was started with; the session lives as long as it does.
    root: Arc<DapClient>,
    /// Asks the user before anything the adapter requests of the client runs.
    approver: Option<Approver>,
    /// Programs the adapter had Vivianne run for it (`runInTerminal`): kept, so they end with the session. Dropping one ends its process tree.
    terminals: StdMutex<Vec<Terminal>>,
    /// The program this session was started for, to tell a child session that runs the same thing from one that runs something else.
    root_program: String,
    /// The connection run control and inspection go to: the root, until a child session (js-debug starts one per process) takes over.
    focus: StdMutex<Arc<DapClient>>,
    children: StdMutex<Vec<Arc<DapClient>>>,
    caps: StdMutex<Value>,
    state: StdMutex<State>,
    tick: watch::Sender<u64>,
}

fn s(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(String::from)
}

impl Session {
    /// The connection to talk to now.
    fn client(&self) -> Arc<DapClient> {
        self.focus.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Send to every connection (the root and each child session, which each need the breakpoints), and answer with the focused one's reply.
    async fn send_all(&self, command: &str, arguments: Value, limit: Duration) -> Result<Value, DapError> {
        let focus = self.client();
        let others: Vec<Arc<DapClient>> = std::iter::once(self.root.clone()).chain(self.children.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned()).filter(|c| !Arc::ptr_eq(c, &focus) && !c.is_closed()).collect();
        for c in others {
            let _ = c.request(command, arguments.clone(), limit).await;
        }
        focus.request(command, arguments, limit).await
    }

    fn bump(&self) {
        self.tick.send_modify(|v| *v += 1);
    }

    fn st(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> Status {
        self.st().status
    }

    pub fn is_live(&self) -> bool {
        self.status() != Status::Terminated && !self.root.is_closed()
    }

    pub fn capability(&self, name: &str) -> bool {
        self.caps.lock().unwrap_or_else(|e| e.into_inner()).get(name).and_then(|v| v.as_bool()) == Some(true)
    }

    pub fn exit_code(&self) -> Option<i64> {
        self.st().exit_code
    }

    pub fn end_note(&self) -> Option<String> {
        self.st().end_note.clone()
    }

    pub fn current_stop(&self) -> Option<Stop> {
        self.st().stop.clone()
    }

    pub fn output(&self) -> String {
        self.st().output.text()
    }

    pub fn breakpoints(&self) -> Vec<(String, Vec<Breakpoint>)> {
        self.st().breakpoints.iter().map(|(p, b)| (p.clone(), b.clone())).collect()
    }

    pub fn function_breakpoints(&self) -> Vec<FunctionBreakpoint> {
        self.st().functions.clone()
    }

    /// Wait until `ready` holds of the state, or `limit` runs out. Returns whether it held.
    async fn wait_until(&self, limit: Duration, ready: impl Fn(&State) -> bool) -> bool {
        let mut rx = self.tick.subscribe();
        let deadline = Instant::now() + limit;
        loop {
            if ready(&self.st()) {
                return true;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || tokio::time::timeout(left, rx.changed()).await.is_err() {
                return ready(&self.st());
            }
        }
    }

}

fn instruction_item(b: &InstructionBreakpoint) -> Value {
    let mut v = json!({ "instructionReference": b.reference });
    if let Some(o) = b.offset {
        v["offset"] = json!(o);
    }
    if let Some(c) = &b.condition {
        v["condition"] = json!(c);
    }
    if let Some(h) = &b.hit_condition {
        v["hitCondition"] = json!(h);
    }
    v
}

fn data_item(b: &DataBreakpoint) -> Value {
    let mut v = json!({ "dataId": b.data_id });
    if let Some(a) = &b.access_type {
        v["accessType"] = json!(a);
    }
    if let Some(c) = &b.condition {
        v["condition"] = json!(c);
    }
    if let Some(h) = &b.hit_condition {
        v["hitCondition"] = json!(h);
    }
    v
}

/// The most modules, sources, instructions, completions and bytes one call returns.
pub const MAX_MODULES: i64 = 100;
pub const MAX_SOURCES: usize = 200;
pub const MAX_INSTRUCTIONS: i64 = 200;
pub const MAX_COMPLETIONS: usize = 50;
pub const MAX_MEMORY_BYTES: i64 = 4096;

impl Session {
}

/// A launch that fails says what the adapter said, and for the one common cause (the Python adapter's module is not installed) what to do.
fn explain_failure(adapter: &str, why: &str, stderr_tail: &str) -> String {
    let all = format!("{why}\n{stderr_tail}");
    if adapter == "debugpy" && all.contains("No module named debugpy") {
        return "the debug adapter debugpy isn't available: install it with `pip install debugpy`".to_string();
    }
    let tail = stderr_tail.trim();
    if tail.is_empty() {
        format!("the {adapter} debug adapter couldn't start the program: {why}")
    } else {
        format!("the {adapter} debug adapter couldn't start the program: {why}\n{tail}")
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
