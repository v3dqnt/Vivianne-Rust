// Copied from Vivianne's original tools (0901 lsp/client.rs).
// Kept as close to the original as possible; do not restyle.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::unwrap_used, clippy::expect_used, clippy::todo, clippy::dbg_macro, dead_code, unused, unsafe_code, missing_debug_implementations)]

//! A single language server connection: spawns the process, speaks LSP's Content-Length-framed JSON-RPC 2.0 over stdin/stdout, routes
//! `textDocument/publishDiagnostics` into a shared map, and answers the requests a server sends back.
//!
//! The wire handling is strict on purpose: headers and bodies are size-bounded, a framing or JSON fault closes the connection (a desynced
//! stream can't be trusted), JSON-RPC errors reach the caller as errors, and a server's own requests always get a reply so it never waits on us.

use vivianne_sandbox::spawn::{self, Handle, Input, Output, Spec};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{oneshot, Mutex};

use super::uri::{path_key, path_to_uri, uri_to_path, utf16_col};
use super::Diagnostic;

mod frames;
pub use frames::*;

const MAX_HEADER_BYTES: u64 = 1 << 16;
const MAX_BODY_BYTES: usize = 32 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// A publish with no document version counts only once nothing newer has followed it for this long: a server often publishes twice in a row
/// as it works (syntax errors first, then the type errors).
const SETTLE: Duration = Duration::from_millis(250);
/// An empty publish without a version from a server this young is the server saying "nothing yet", not "no problems".
const COLD_PUBLISH: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(50);
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// `initialize` of a big project (rust-analyzer, tsserver) is slow: omp allows 30 seconds.
const INIT_TIMEOUT: Duration = Duration::from_secs(30);
/// How many lines of the server's own stderr are kept for the message when it dies.
const STDERR_LINES: usize = 20;
/// How many documents stay open in one server before the longest-open is closed.
const MAX_OPEN_DOCS: usize = 40;

type Writer = Arc<Mutex<Box<dyn AsyncWrite + Unpin + Send>>>;
type Pending = Arc<Mutex<HashMap<i64, oneshot::Sender<Result<Value, String>>>>>;

/// What a server last published for one file, and when.
pub struct Published {
    pub items: Vec<Diagnostic>,
    /// The document version the server says it checked, when it says.
    pub version: Option<i64>,
    /// Which publish this was, counting from 1 across the whole connection.
    pub seq: u64,
    pub at: Instant,
}

pub type PublishedByFile = HashMap<String, Published>;

/// What was sent to the server for a file, to tell its answer from an older one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncMark {
    /// The document version sent.
    pub version: i64,
    /// How many publishes had arrived by then: an unversioned one counts only if it is later.
    pub seq: u64,
}

pub struct LspClient {
    writer: Writer,
    next_id: AtomicI64,
    pending: Pending,
    pub diagnostics: Arc<Mutex<PublishedByFile>>,
    publishes: Arc<AtomicU64>,
    started: Instant,
    docs: Mutex<OpenDocs>,
    capabilities: Mutex<Value>,
    root: String,
    /// Requests waiting for an answer: a client with any is never idle (omp issue #8390).
    in_flight: Arc<AtomicUsize>,
    last_activity: StdMutex<Instant>,
    /// `$/progress` tokens that have begun and not ended: the server is still loading or indexing while there are any.
    progress: Arc<StdMutex<HashSet<String>>>,
    stderr: Arc<StdMutex<VecDeque<String>>>,
    closed: Arc<AtomicBool>,
    child: Mutex<Option<Handle>>,
}

#[derive(Default)]
struct OpenDocs {
    version: HashMap<String, i64>,
    /// Oldest first: the comparable key and the URI the server was told.
    order: VecDeque<(String, String)>,
}

/// One frame, written whole. The wait for the writer's turn and the write itself are bounded together: a server that stops reading its stdin
/// (its pipe full) must cost the caller a failure, not a hang, and must not hold the lock against the frames queued behind this one.
async fn write_frame(writer: &Writer, message: &Value) -> Result<(), String> {
    let body = serde_json::to_string(message).map_err(|e| e.to_string())?;
    let frame = format!("Content-Length: {}\r\n\r\n{body}", body.len());
    let write = async {
        let mut w = writer.lock().await;
        w.write_all(frame.as_bytes()).await.map_err(|e| e.to_string())?;
        w.flush().await.map_err(|e| e.to_string())
    };
    match tokio::time::timeout(WRITE_TIMEOUT, write).await {
        Ok(r) => r,
        Err(_) => Err("the language server is not reading its input".into()),
    }
}

/// Counts a request while it waits; when it settles (any way) the client counts as active again from that moment.
struct InFlight<'a> {
    count: &'a AtomicUsize,
    last: &'a StdMutex<Instant>,
}

impl<'a> InFlight<'a> {
    fn start(count: &'a AtomicUsize, last: &'a StdMutex<Instant>) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        *last.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
        Self { count, last }
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.count.fetch_sub(1, Ordering::SeqCst);
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }
}

/// Sends `$/cancelRequest` for a request whose caller went away (timed out, or the turn was stopped and the future dropped).
struct CancelOnDrop {
    id: i64,
    pending: Pending,
    writer: Writer,
    armed: bool,
}

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let (id, pending, writer) = (self.id, self.pending.clone(), self.writer.clone());
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            rt.spawn(async move {
                pending.lock().await.remove(&id);
                let _ = write_frame(&writer, &json!({ "jsonrpc": "2.0", "method": "$/cancelRequest", "params": { "id": id } })).await;
            });
        }
    }
}

/// The section of a `workspace/configuration` request, looked up by its dotted name in what the client was configured with (`null` when absent).
pub(crate) fn config_section(settings: &Value, section: &str) -> Value {
    if section.is_empty() {
        return settings.clone();
    }
    let mut cur = settings;
    for part in section.split('.') {
        match cur.get(part) {
            Some(v) => cur = v,
            // A flat key such as "python.analysis" is also a valid way to write settings.
            None => return settings.get(section).cloned().unwrap_or(Value::Null),
        }
    }
    cur.clone()
}

impl LspClient {
    /// Spawn `command args...` and perform the LSP `initialize`/`initialized` handshake.
    pub async fn spawn(command: &str, args: &[&str], root_dir: &str, init_options: &Value, settings: &Value) -> Result<Arc<Self>, String> {
        let argv: Vec<&str> = std::iter::once(command).chain(args.iter().copied()).collect();
        let mut spec = Spec::new(argv, root_dir);
        spec.stdin = Input::Pipe;
        spec.stdout = Output::Pipe;
        spec.stderr = Output::Pipe;
        let mut child = spawn::spawn(spec).map_err(|e| format!("failed to spawn {command}: {e}"))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let stderr = child.stderr.take();
        let client = Self::over(Box::new(stdout), Box::new(stdin), Some(child), root_dir, settings.clone());
        if let Some(stderr) = stderr {
            // Read so the server never blocks on a full pipe; the last lines are what it said on the way out.
            let tail = client.stderr.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let mut t = tail.lock().unwrap_or_else(|e| e.into_inner());
                    if t.len() >= STDERR_LINES {
                        t.pop_front();
                    }
                    t.push_back(line);
                }
            });
        }
        client.handshake(root_dir, init_options, settings).await?;
        Ok(client)
    }

    /// A client over any pair of streams (the process pipes, or a test's in-memory ones).
    fn over(read: Box<dyn AsyncRead + Unpin + Send>, write: Box<dyn AsyncWrite + Unpin + Send>, child: Option<Handle>, root: &str, settings: Value) -> Arc<Self> {
        let writer: Writer = Arc::new(Mutex::new(write));
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let diagnostics = Arc::new(Mutex::new(HashMap::new()));
        let publishes = Arc::new(AtomicU64::new(0));
        let closed = Arc::new(AtomicBool::new(false));
        let progress: Arc<StdMutex<HashSet<String>>> = Arc::new(StdMutex::new(HashSet::new()));
        let stderr: Arc<StdMutex<VecDeque<String>>> = Arc::new(StdMutex::new(VecDeque::new()));
        let shared = Shared { writer: writer.clone(), pending: pending.clone(), diagnostics: diagnostics.clone(), publishes: publishes.clone(), root: root.to_string(), settings, progress: progress.clone(), stderr: stderr.clone() };
        tokio::spawn(read_loop(read, shared, closed.clone()));
        Arc::new(Self {
            writer,
            next_id: AtomicI64::new(1),
            pending,
            diagnostics,
            publishes,
            started: Instant::now(),
            docs: Mutex::new(OpenDocs::default()),
            capabilities: Mutex::new(Value::Null),
            root: root.to_string(),
            in_flight: Arc::new(AtomicUsize::new(0)),
            last_activity: StdMutex::new(Instant::now()),
            progress,
            stderr,
            closed,
            child: Mutex::new(child),
        })
    }

    async fn handshake(&self, root_dir: &str, init_options: &Value, settings: &Value) -> Result<(), String> {
        let mut params = json!({
            "processId": std::process::id(),
            "rootUri": path_to_uri(root_dir),
            "workspaceFolders": [{ "uri": path_to_uri(root_dir), "name": std::path::Path::new(root_dir).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() }],
            "capabilities": {
                "general": { "positionEncodings": ["utf-16"] },
                "window": { "workDoneProgress": true },
                "workspace": {
                    "configuration": true,
                    "applyEdit": true,
                    "workspaceEdit": { "documentChanges": true, "resourceOperations": ["create", "rename", "delete"] },
                    "symbol": {}
                },
                "textDocument": {
                    "publishDiagnostics": { "relatedInformation": true, "versionSupport": true },
                    "diagnostic": { "dynamicRegistration": false, "relatedDocumentSupport": false },
                    "synchronization": { "didSave": true },
                    "definition": { "linkSupport": false },
                    "typeDefinition": { "linkSupport": false },
                    "references": {},
                    "implementation": { "linkSupport": false },
                    "documentSymbol": { "hierarchicalDocumentSymbolSupport": true },
                    "rename": { "prepareSupport": true },
                    "codeAction": { "codeActionLiteralSupport": { "codeActionKind": { "valueSet": ["", "quickfix", "refactor", "refactor.extract", "refactor.inline", "refactor.rewrite", "source", "source.organizeImports", "source.fixAll"] } }, "resolveSupport": { "properties": ["edit"] } },
                    "formatting": {},
                    "hover": { "contentFormat": ["markdown", "plaintext"] }
                }
            }
        });
        if !init_options.is_null() {
            params["initializationOptions"] = init_options.clone();
        }
        let init = self.request_within("initialize", params, INIT_TIMEOUT).await?;
        *self.capabilities.lock().await = init.get("capabilities").cloned().unwrap_or(Value::Null);
        self.notify("initialized", json!({})).await?;
        // Servers read their settings from here as well as by asking for them.
        self.notify("workspace/didChangeConfiguration", json!({ "settings": if settings.is_null() { json!({}) } else { settings.clone() } })).await
    }

    /// The file was written: servers that check on save (rust-analyzer runs cargo check, others lint) only report errors after this.
    pub async fn did_save(&self, path: &str) {
        if self.docs.lock().await.version.contains_key(&path_key(path)) {
            let _ = self.notify("textDocument/didSave", json!({ "textDocument": { "uri": path_to_uri(path) } })).await;
        }
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let first = self.request_within(method, params.clone(), REQUEST_TIMEOUT).await;
        // `ContentModified` means the server was mid-change (indexing): once more, shortly. A command is never repeated.
        if matches!(&first, Err(e) if e.contains("-32801")) && method != "workspace/executeCommand" {
            tokio::time::sleep(Duration::from_millis(200)).await;
            return self.request_within(method, params, REQUEST_TIMEOUT).await;
        }
        first
    }

    async fn request_within(&self, method: &str, params: Value, limit: Duration) -> Result<Value, String> {
        if self.is_closed() {
            return Err("the language server has exited".into());
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let _busy = InFlight::start(&self.in_flight, &self.last_activity);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id, tx);
        if let Err(e) = write_frame(&self.writer, &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).await {
            self.pending.lock().await.remove(&id);
            return Err(e);
        }
        // Armed until an answer is in: a timeout, or this future being dropped when the turn is stopped, tells the server to stop working on it.
        let mut cancel = CancelOnDrop { id, pending: self.pending.clone(), writer: self.writer.clone(), armed: true };
        match tokio::time::timeout(limit, rx).await {
            Ok(Ok(r)) => {
                cancel.armed = false;
                r
            }
            Ok(Err(_)) => {
                cancel.armed = false;
                Err(format!("{method}: the language server closed the connection"))
            }
            Err(_) => Err(format!("{method} timed out")),
        }
    }

    async fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        write_frame(&self.writer, &json!({ "jsonrpc": "2.0", "method": method, "params": params })).await
    }

    /// Tell the server about a file so it publishes diagnostics for it, re-sending the content if it is already open. Fails (rather than
    /// sending an empty document) when the file can't be read.
    pub async fn touch_file(&self, path: &str) -> Result<SyncMark, String> {
        let text = tokio::fs::read_to_string(path).await.map_err(|e| format!("can't read {path}: {e}"))?;
        self.sync(path, text).await
    }

    /// Send `text` as the current content of `path`.
    async fn sync(&self, path: &str, text: String) -> Result<SyncMark, String> {
        let uri = path_to_uri(path);
        let key = path_key(path);
        let language_id = std::path::Path::new(path).extension().and_then(|e| e.to_str()).and_then(super::language_id_for_extension).unwrap_or("plaintext");

        let (version, is_new, evict) = {
            let mut docs = self.docs.lock().await;
            let is_new = !docs.version.contains_key(&key);
            let v = docs.version.entry(key.clone()).or_insert(0);
            *v += 1;
            let version = *v;
            if is_new {
                docs.order.push_back((key.clone(), uri.clone()));
            }
            let evict = if docs.order.len() > MAX_OPEN_DOCS { docs.order.pop_front() } else { None };
            if let Some((old, _)) = &evict {
                docs.version.remove(old);
            }
            (version, is_new, evict)
        };
        if let Some((old, old_uri)) = evict {
            self.diagnostics.lock().await.remove(&old);
            let _ = self.notify("textDocument/didClose", json!({ "textDocument": { "uri": old_uri } })).await;
        }
        // Taken before the notice leaves: whatever is published after this answers the text just sent.
        let mark = SyncMark { version, seq: self.publishes.load(Ordering::SeqCst) };
        if is_new {
            self.notify("textDocument/didOpen", json!({ "textDocument": { "uri": uri, "languageId": language_id, "version": version, "text": text } })).await?;
        } else {
            self.notify("textDocument/didChange", json!({ "textDocument": { "uri": uri, "version": version }, "contentChanges": [{ "text": text }] })).await?;
        }
        Ok(mark)
    }

    /// The diagnostics for the text last sent for `path` (`mark`), or `None` when the server has not said within `wait`. Never an older
    /// report: after an edit the server's previous publish is stale, and taking it would show errors already fixed (or none just introduced).
    /// A server that can be asked is asked (pull diagnostics); otherwise a publish is accepted when it names this document version, or, with no
    /// version, when it came after the edit and has settled.
    pub async fn fresh_report(&self, path: &str, mark: &SyncMark, wait: Duration) -> Option<Vec<Diagnostic>> {
        let key = path_key(path);
        let deadline = Instant::now() + wait;
        if self.supports("diagnosticProvider").await {
            if let Some(items) = self.pull(path, &key, mark, deadline).await {
                return Some(items);
            }
        }
        loop {
            if let Some(p) = self.diagnostics.lock().await.get(&key) {
                if is_fresh(p, mark, self.started.elapsed(), Instant::now()) {
                    return Some(p.items.clone());
                }
            }
            if self.is_closed() || Instant::now() >= deadline {
                return None;
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// Ask the server for this document's diagnostics (`textDocument/diagnostic`). `None` when it declines, can't answer, or time runs out:
    /// the caller then waits for a publish instead.
    async fn pull(&self, path: &str, key: &str, mark: &SyncMark, deadline: Instant) -> Option<Vec<Diagnostic>> {
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            match self.request_within("textDocument/diagnostic", json!({ "textDocument": { "uri": path_to_uri(path) } }), left).await {
                Ok(report) => {
                    let items: Vec<Diagnostic> = match report.get("kind").and_then(|k| k.as_str()) {
                        Some("full") => report.get("items").and_then(|i| serde_json::from_value(i.clone()).ok()).unwrap_or_default(),
                        // Nothing changed since the last report: that report still stands.
                        Some("unchanged") => return self.diagnostics.lock().await.get(key).map(|p| p.items.clone()),
                        // `null` is the server declining this document.
                        _ => return None,
                    };
                    let seq = self.publishes.fetch_add(1, Ordering::SeqCst) + 1;
                    let mut held = self.diagnostics.lock().await;
                    // What the server pushed for this same text counts too: some servers report different things each way.
                    let pushed = held.get(key).filter(|p| is_fresh(p, mark, self.started.elapsed(), Instant::now())).map(|p| p.items.clone()).unwrap_or_default();
                    let items = merge_diagnostics(items, pushed);
                    held.insert(key.to_string(), Published { items: items.clone(), version: Some(mark.version), seq, at: Instant::now() });
                    return Some(items);
                }
                // The server was busy with a change (-32801) or cancelled the request (-32802): ask again shortly.
                Err(e) if e.contains("-32801") || e.contains("-32802") => tokio::time::sleep(Duration::from_millis(100)).await,
                Err(_) => return None,
            }
        }
    }

    /// Whether the server advertised `provider` (a `…Provider` capability).
    async fn supports(&self, provider: &str) -> bool {
        !matches!(self.capabilities.lock().await.get(provider), None | Some(Value::Null) | Some(Value::Bool(false)))
    }

    /// One navigation request. `line` and `col` are 1-based and `col` counts characters.
    pub async fn query(&self, op: &str, path: &str, line: u32, col: u32) -> Result<Value, String> {
        let (method, provider) = match op {
            "goToDefinition" => ("textDocument/definition", "definitionProvider"),
            "findReferences" => ("textDocument/references", "referencesProvider"),
            "goToImplementation" => ("textDocument/implementation", "implementationProvider"),
            "goToTypeDefinition" => ("textDocument/typeDefinition", "typeDefinitionProvider"),
            "hover" => ("textDocument/hover", "hoverProvider"),
            other => return Err(format!("unknown operation '{other}'")),
        };
        if !self.supports(provider).await {
            return Err(format!("this language server does not support {op}"));
        }
        let mut params = self.position_params(path, line, col).await?;
        if op == "findReferences" {
            params["context"] = json!({ "includeDeclaration": true });
        }
        self.request(method, params).await
    }

    /// `TextDocumentPositionParams` for a 1-based `line` and character `col`, after the file's current text has been sent to the server.
    pub async fn position_params(&self, path: &str, line: u32, col: u32) -> Result<Value, String> {
        let text = tokio::fs::read_to_string(path).await.map_err(|e| format!("can't read {path}: {e}"))?;
        let line0 = line.saturating_sub(1);
        let text_line = text.lines().nth(line0 as usize).ok_or_else(|| format!("line {line} is past the end of the file"))?;
        let character = utf16_col(text_line, col.saturating_sub(1));
        self.sync(path, text).await?;
        Ok(json!({ "textDocument": { "uri": path_to_uri(path) }, "position": { "line": line0, "character": character } }))
    }

    /// Any request, for the tools that ask for more than navigation. The caller has checked `supports` where it matters.
    pub async fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        self.request(method, params).await
    }

    /// Whether the server advertised `provider` (a `…Provider` capability).
    pub async fn has(&self, provider: &str) -> bool {
        self.supports(provider).await
    }

    pub async fn capabilities(&self) -> Value {
        self.capabilities.lock().await.clone()
    }

    pub fn root(&self) -> &str {
        &self.root
    }

    /// The paths this server has open, and how many diagnostics it last published for each.
    pub async fn open_files(&self) -> Vec<String> {
        self.docs.lock().await.order.iter().map(|(_, uri)| uri_to_path(uri)).collect()
    }

    /// Whether the client may be shut down for being idle: nothing is waiting on it, and it has been quiet for `timeout`.
    pub fn is_idle(&self, timeout: Duration) -> bool {
        self.in_flight.load(Ordering::SeqCst) == 0 && self.last_activity.lock().unwrap_or_else(|e| e.into_inner()).elapsed() > timeout
    }

    /// The server's last words on stderr, joined: why it died.
    pub fn stderr_tail(&self) -> String {
        self.stderr.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect::<Vec<_>>().join(" | ")
    }

    /// Wait until the server reports no work in progress (project load, indexing), for at most `limit`. `true` when it is idle.
    pub async fn wait_until_loaded(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        loop {
            if self.progress.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
                return true;
            }
            if self.is_closed() || Instant::now() >= deadline {
                return false;
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// `workspace/didChangeWatchedFiles` for files changed on disk by something other than the server (type 1 created, 2 changed, 3 deleted).
    pub async fn notify_watched(&self, changes: &[(String, u8)]) {
        if changes.is_empty() {
            return;
        }
        let events: Vec<Value> = changes.iter().map(|(p, t)| json!({ "uri": path_to_uri(p), "type": t })).collect();
        let _ = tokio::time::timeout(Duration::from_secs(2), self.notify("workspace/didChangeWatchedFiles", json!({ "changes": events }))).await;
    }

    /// Tell the server a file on disk was written by someone else (a workspace edit, a rename) so its view matches.
    pub async fn refresh(&self, path: &str) {
        if self.docs.lock().await.version.contains_key(&path_key(path)) {
            let _ = self.touch_file(path).await;
        }
    }

    pub async fn shutdown(&self) {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(3), self.request("shutdown", Value::Null)).await;
        let _ = self.notify("exit", Value::Null).await;
        if let Some(child) = self.child.lock().await.as_mut() {
            child.terminate();
            child.wait_for_exit(std::time::Duration::from_secs(5)).await;
        }
    }
}


/// What the reading task needs from the client.
struct Shared {
    writer: Writer,
    pending: Pending,
    diagnostics: Arc<Mutex<PublishedByFile>>,
    publishes: Arc<AtomicU64>,
    /// The workspace: an edit the server asks us to apply must stay inside it.
    root: String,
    /// What the client answers `workspace/configuration` from.
    settings: Value,
    progress: Arc<StdMutex<HashSet<String>>>,
    stderr: Arc<StdMutex<VecDeque<String>>>,
}


#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "client_real_server_tests.rs"]
mod real_server_tests;
