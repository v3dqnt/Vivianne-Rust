//! `viv apps mcp`: an MCP server on standard input and output that offers the person's agent the tools micro-apps
//! registered. It reaches the running app API server as a host (the token in `apps/host.token`), lists the tools as
//! `<app>__<tool>` and relays each call. Any MCP client can use it, Vivianne's own included; an app tool is on no
//! allow list, so the agent asks the person before each call.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::{mpsc, oneshot};

use futures::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio_tungstenite::tungstenite::Message;

use crate::server::{endpoint_path, host_token_path};

/// Serves MCP on this process's standard input and output, until input ends.
pub async fn serve_stdio(home: &Path) -> Result<(), String> {
    let endpoint: Value = std::fs::read_to_string(endpoint_path(home))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or("the app API is not running (start it with `viv apps serve`)")?;
    let url = endpoint["url"]
        .as_str()
        .ok_or("apps/endpoint.json has no url")?;
    let token = std::fs::read_to_string(host_token_path(home))
        .map_err(|_| "apps/host.token is missing; restart `viv apps serve`")?;
    let input = tokio::io::BufReader::new(tokio::io::stdin());
    bridge(input, tokio::io::stdout(), url, token.trim(), here()).await
}

/// Answers from the server, by request id.
type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

/// The bridge's side of the server connection: requests go out through `send`; a reader task routes each answer.
#[derive(Clone)]
struct Client {
    send: mpsc::UnboundedSender<String>,
    pending: Pending,
    next: Arc<AtomicU64>,
}

impl Client {
    async fn rpc(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, tx);
        let request = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        if self.send.send(request.to_string()).is_err() {
            return Err("the app API closed".to_owned());
        }
        rx.await
            .unwrap_or_else(|_| Err("the app API closed".to_owned()))
    }
}

/// Relays MCP lines from `input` to the server at `url`, answering on `output`. Each request is answered on its own,
/// so a tool that is slow to answer holds up nothing else.
pub async fn bridge<R, W>(
    input: R,
    mut output: W,
    url: &str,
    token: &str,
    workspace: Option<String>,
) -> Result<(), String>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let (ws, _) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|e| format!("the app API: {e}"))?;
    let (mut sink, mut stream) = ws.split();
    let (send, mut outbox) = mpsc::unbounded_channel::<String>();
    tokio::spawn(async move {
        while let Some(text) = outbox.recv().await {
            if sink.send(Message::text(text)).await.is_err() {
                break;
            }
        }
    });
    let pending: Pending = Arc::default();
    let routes = pending.clone();
    tokio::spawn(async move {
        while let Some(Ok(frame)) = stream.next().await {
            let Message::Text(text) = frame else { continue };
            let Ok(v) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let Some(id) = v["id"].as_u64() else { continue };
            let waiting = routes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&id);
            if let Some(reply) = waiting {
                let _ = reply.send(match v.get("error") {
                    Some(e) => Err(e["message"].as_str().unwrap_or("failed").to_owned()),
                    None => Ok(v["result"].clone()),
                });
            }
        }
        // The server is gone: everything still waiting fails.
        routes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    });
    let client = Client {
        send,
        pending,
        next: Arc::new(AtomicU64::new(1)),
    };
    client.rpc("host.hello", json!({ "token": token })).await?;

    let (replies, mut answered) = mpsc::unbounded_channel::<String>();
    let mut lines = input.lines();
    let mut open = 0usize;
    let mut reading = true;
    while reading || open > 0 {
        tokio::select! {
            line = lines.next_line(), if reading => {
                let Some(line) = line.map_err(|e| e.to_string())? else {
                    reading = false;
                    continue;
                };
                let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
                // Notifications (no id) need no answer.
                let Some(id) = msg.get("id").cloned() else { continue };
                open += 1;
                let (client, replies, workspace) = (client.clone(), replies.clone(), workspace.clone());
                tokio::spawn(async move {
                    let reply = match answer(&client, &msg, workspace.as_deref()).await {
                        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                        Err((code, message)) => {
                            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
                        }
                    };
                    let _ = replies.send(reply.to_string());
                });
            }
            Some(reply) = answered.recv() => {
                open -= 1;
                output.write_all(format!("{reply}\n").as_bytes()).await.map_err(|e| e.to_string())?;
                output.flush().await.map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}
/// The folder this server was started in: the agent that launches it works there, so only apps approved for it are offered.
fn here() -> Option<String> {
    std::env::current_dir()
        .ok()
        .map(|p| p.display().to_string())
}

async fn answer(
    client: &Client,
    msg: &Value,
    workspace: Option<&str>,
) -> Result<Value, (i64, String)> {
    let params = &msg["params"];
    match msg["method"].as_str().unwrap_or_default() {
        "initialize" => Ok(json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "vivianne-apps", "version": env!("CARGO_PKG_VERSION") },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => {
            let listed = client
                .rpc("tools.list", json!({ "workspace": workspace }))
                .await
                .map_err(|e| (-32603, e))?;
            let tools: Vec<Value> = listed["tools"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|t| {
                    json!({ "name": t["name"], "description": t["description"], "inputSchema": t["input_schema"] })
                })
                .collect();
            Ok(json!({ "tools": tools }))
        }
        "tools/call" => {
            let call = json!({ "name": params["name"], "arguments": params["arguments"], "workspace": workspace });
            Ok(match client.rpc("tools.call", call).await {
                Ok(v) => {
                    let text = match (&v["text"], &v) {
                        (Value::String(t), _) | (_, Value::String(t)) => t.clone(),
                        _ => v.to_string(),
                    };
                    json!({ "content": [{ "type": "text", "text": text }], "isError": v["is_error"] == true })
                }
                Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
            })
        }
        method => Err((-32601, format!("no method {method}"))),
    }
}
