//! The app API server: a WebSocket on 127.0.0.1 that speaks [`crate::wire`].
//!
//! Every browser page can open a WebSocket to localhost, so a handshake that carries an `Origin` header (only browsers
//! send one) or a `Host` other than this loopback address is refused. Every call after `hello` is checked against
//! [`Grants`] read fresh from disk, so `viv apps disable` (the kill switch) takes effect at once: a watcher cancels the
//! app's runs and closes its connections within half a second.
//!
//! Agents are run by a [`Runner`] the caller hands in. Micro-app sessions always run in Ask mode and a question for the
//! person is refused, never answered by the app (R4.1, R4.2).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures::{SinkExt as _, StreamExt as _};
use serde_json::json;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{
    ErrorResponse, Request as HsRequest, Response,
};
use tokio_util::sync::CancellationToken;

use crate::API_VERSION;
use crate::audit::Audit;
use crate::broker::Broker;
use crate::grants::Grants;
use crate::wire::{Complete, Completion, SessionEvent, Status};

mod calls;
mod more;
pub mod sessions;
use calls::handle;

/// One run of a micro-app session.
#[derive(Debug, Clone)]
pub struct RunSpec {
    pub app: String,
    /// Also the saved conversation's id.
    pub session_id: String,
    /// Canonical, and one of the app's approved folders.
    pub workspace: PathBuf,
    pub provider: String,
    pub model: String,
    pub prompt: String,
    /// The state folder (`~/.viv`), where questions for the person are put.
    pub home: PathBuf,
    /// Whether the app was granted `network`: without it the run has no tool that reaches the network.
    pub network: bool,
    /// Whether the app was granted `write_outside_project`: without it a change outside the folder is refused, not asked.
    pub write_outside: bool,
}

/// Runs agents for the server. Implemented where the runtime is (`vivianne_remote::apps`).
pub trait Runner: Send + Sync + 'static {
    /// Starts a run and returns at once. The run reports through `events` and ends with a last event
    /// ([`SessionEvent::is_last`]). It must run in Ask mode and refuse every approval, and stop when `cancel` fires.
    fn start(
        &self,
        spec: RunSpec,
        events: mpsc::UnboundedSender<SessionEvent>,
        cancel: CancellationToken,
    ) -> Result<(), String>;

    /// One model answer on this machine's keys, with no tools: text pieces go to `deltas`, the whole answer is
    /// returned. It must stop at `req.max_tokens` (already capped by the server) and when `cancel` fires.
    fn complete(
        &self,
        req: Complete,
        deltas: mpsc::UnboundedSender<String>,
        cancel: CancellationToken,
    ) -> Later<Completion> {
        let _ = (req, deltas, cancel);
        Box::pin(async { Err("this Vivianne runs no models for apps".to_owned()) })
    }

    /// Saves `text` in `workspace`'s project memory, marked as written by `app`, where the agent recalls it but it is
    /// never put in every prompt. Project scope only; refused while memory is off for the project.
    fn remember(&self, workspace: PathBuf, app: String, text: String) -> Later<()> {
        let _ = (workspace, app, text);
        Box::pin(async { Err("this Vivianne keeps no memory for apps".to_owned()) })
    }

    /// Up to `limit` of `workspace`'s project memories that match `query` (never the person's own, user-wide ones).
    fn recall(&self, workspace: PathBuf, query: String, limit: usize) -> Later<Vec<String>> {
        let _ = (workspace, query, limit);
        Box::pin(async { Err("this Vivianne keeps no memory for apps".to_owned()) })
    }
}

/// A [`Runner`] answer that comes later.
pub type Later<T> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, String>> + Send>>;

/// The token a host (`viv apps mcp`) shows to reach the apps' tools: `<home>/apps/host.token`, new each start. Anyone
/// who can read the person's `~/.viv` can read it, and no one else.
#[must_use]
pub fn host_token_path(home: &Path) -> PathBuf {
    home.join("apps").join("host.token")
}

/// The address of an app API server already answering for `home`, if one is.
pub async fn running(home: &Path) -> Option<String> {
    let text = std::fs::read_to_string(endpoint_path(home)).ok()?;
    let endpoint: serde_json::Value = serde_json::from_str(&text).ok()?;
    let url = endpoint["url"].as_str()?.to_owned();
    let addr = url.strip_prefix("ws://")?.to_owned();
    let answered = tokio::time::timeout(Duration::from_millis(500), TcpStream::connect(addr)).await;
    matches!(answered, Ok(Ok(_))).then_some(url)
}

/// Where the running server is, for apps to find: `<home>/apps/endpoint.json`.
#[must_use]
pub fn endpoint_path(home: &Path) -> PathBuf {
    home.join("apps").join("endpoint.json")
}

struct Session {
    app: String,
    cancel: Option<CancellationToken>,
}

struct Shared {
    home: PathBuf,
    audit: Audit,
    runner: Arc<dyn Runner>,
    port: u16,
    sessions: Mutex<HashMap<String, Session>>,
    /// App ids switched off or forgotten since the last look.
    killed: broadcast::Sender<String>,
    broker: Broker,
    host_token: String,
    next_conn: std::sync::atomic::AtomicU64,
}

/// One connection: an app (after `hello`), a host (after `host.hello`), or neither yet.
struct Conn {
    id: u64,
    app: Option<String>,
    /// The pairing this connection proved at `hello` (its token's hash). A call is refused once the app's pairing
    /// differs (revoked, then paired again), so an idle connection never inherits a later approval.
    paired: Option<String>,
    host: bool,
    out: mpsc::UnboundedSender<String>,
    /// Fires when the connection closes: what it started on its own stops.
    cancel: CancellationToken,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(crate) fn new_secret(bytes: usize) -> String {
    use rand::RngCore as _;
    let mut buf = vec![0u8; bytes];
    rand::rng().fill_bytes(&mut buf);
    crate::grants::hex(&buf)
}

/// A bound server. [`Bound::run`] serves until `stop` fires.
pub struct Bound {
    listener: TcpListener,
    shared: Arc<Shared>,
}

impl std::fmt::Debug for Bound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bound")
            .field("port", &self.shared.port)
            .finish_non_exhaustive()
    }
}

/// Binds 127.0.0.1:`port` (0 picks one) and writes the endpoint file under `home`.
pub async fn bind(home: &Path, runner: Arc<dyn Runner>, port: u16) -> Result<Bound, String> {
    // One server per home: the files below say where it is, and a second would take them over.
    if let Some(url) = running(home).await {
        return Err(format!("the app API is already running at {url}"));
    }
    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let path = endpoint_path(home);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let endpoint = json!({ "url": format!("ws://127.0.0.1:{port}"), "api_version": API_VERSION });
    std::fs::write(&path, endpoint.to_string()).map_err(|e| e.to_string())?;
    let host_token = new_secret(32);
    std::fs::write(host_token_path(home), &host_token).map_err(|e| e.to_string())?;
    let (killed, _) = broadcast::channel(64);
    Ok(Bound {
        listener,
        shared: Arc::new(Shared {
            home: home.to_path_buf(),
            audit: Audit::new(home),
            runner,
            port,
            sessions: Mutex::new(HashMap::new()),
            killed,
            broker: Broker::default(),
            host_token,
            next_conn: std::sync::atomic::AtomicU64::new(1),
        }),
    })
}

impl Bound {
    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], self.shared.port))
    }

    pub async fn run(self, stop: CancellationToken) {
        tokio::spawn(watch(self.shared.clone(), stop.clone()));
        loop {
            tokio::select! {
                () = stop.cancelled() => break,
                accepted = self.listener.accept() => {
                    if let Ok((stream, peer)) = accepted && peer.ip().is_loopback() {
                        tokio::spawn(connection(stream, self.shared.clone(), stop.clone()));
                    }
                }
            }
        }
        // Only this server's own files: another may have started since.
        let home = &self.shared.home;
        let mine = format!("ws://127.0.0.1:{}", self.shared.port);
        if std::fs::read_to_string(endpoint_path(home)).is_ok_and(|t| t.contains(&mine)) {
            let _ = std::fs::remove_file(endpoint_path(home));
        }
        if std::fs::read_to_string(host_token_path(home)).is_ok_and(|t| t == self.shared.host_token)
        {
            let _ = std::fs::remove_file(host_token_path(home));
        }
    }
}

/// The kill switch's watcher: cancels the runs of apps that are no longer approved and tells their connections.
async fn watch(shared: Arc<Shared>, stop: CancellationToken) {
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    loop {
        tokio::select! {
            () = stop.cancelled() => return,
            _ = tick.tick() => {}
        }
        // A file that cannot be read allows nothing (R4.2): every run stops.
        let grants = Grants::load(&shared.home).unwrap_or_default();
        let mut sessions = shared
            .sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut gone: Vec<String> = Vec::new();
        for s in sessions.values_mut() {
            let off = matches!(grants.status(&s.app), None | Some(Status::Disabled));
            if off {
                if let Some(c) = s.cancel.take() {
                    c.cancel();
                }
                if !gone.contains(&s.app) {
                    gone.push(s.app.clone());
                }
            }
        }
        sessions.retain(|_, s| !gone.contains(&s.app));
        drop(sessions);
        for (id, app) in &grants.apps {
            if app.status == Status::Disabled && !gone.contains(id) {
                gone.push(id.clone());
            }
        }
        for id in gone {
            let _ = shared.killed.send(id);
        }
    }
}

fn handshake_ok(req: &HsRequest, port: u16) -> bool {
    let headers = req.headers();
    if headers.contains_key("origin") {
        return false;
    }
    let host = headers
        .get("host")
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
}

#[allow(clippy::result_large_err)] // tungstenite's own callback type.
async fn connection(stream: TcpStream, shared: Arc<Shared>, stop: CancellationToken) {
    let port = shared.port;
    let check = move |req: &HsRequest, resp: Response| -> Result<Response, ErrorResponse> {
        if handshake_ok(req, port) {
            Ok(resp)
        } else {
            let mut refused = ErrorResponse::new(Some("micro-apps only".to_owned()));
            *refused.status_mut() = tokio_tungstenite::tungstenite::http::StatusCode::FORBIDDEN;
            Err(refused)
        }
    };
    // One message is at most 1 MiB: nothing in the API needs more, and an app cannot make the server hold 64 MiB.
    let limits = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(1 << 20))
        .max_frame_size(Some(1 << 20));
    let Ok(ws) = tokio_tungstenite::accept_hdr_async_with_config(stream, check, Some(limits)).await
    else {
        return;
    };
    let (mut sink, mut source) = ws.split();
    let (out, mut outbox) = mpsc::unbounded_channel::<String>();
    let mut killed = shared.killed.subscribe();
    let cancel = stop.child_token();
    let mut conn = Conn {
        id: shared
            .next_conn
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        app: None,
        paired: None,
        host: false,
        out: out.clone(),
        cancel: cancel.clone(),
    };
    loop {
        tokio::select! {
            () = stop.cancelled() => break,
            Some(text) = outbox.recv() => {
                if sink.send(Message::text(text)).await.is_err() { break }
            }
            Ok(id) = killed.recv() => {
                if conn.app.as_deref() == Some(id.as_str()) { break }
            }
            frame = source.next() => {
                let Some(Ok(frame)) = frame else { break };
                let text = match frame {
                    Message::Text(t) => t.to_string(),
                    Message::Close(_) => break,
                    _ => continue,
                };
                if let Some(reply) = handle(&shared, &mut conn, &text) {
                    let _ = out.send(reply);
                }
            }
        }
    }
    cancel.cancel();
    if let Some(app) = &conn.app {
        shared.broker.gone(app, Some(conn.id));
    }
    let _ = sink.close().await;
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tests_more.rs"]
mod tests_more;
