//! Transport-agnostic MCP connection: wraps either a stdio child process
//! (newline-delimited JSON-RPC) or an HTTP endpoint (JSON-RPC over POST),
//! behind one `McpConnection` API.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{Mutex, oneshot};

use super::{McpServerConfig, McpToolDef, McpTransportConfig};

enum Inner {
    Stdio {
        stdin: Mutex<tokio::process::ChildStdin>,
        child: Mutex<tokio::process::Child>,
        pending: Arc<Mutex<HashMap<i64, oneshot::Sender<Value>>>>,
        /// Ends the server and whatever it started when the connection is dropped.
        _tree: crate::proc::TreeKillOnDrop,
    },
    Http {
        url: String,
        headers: HashMap<String, String>,
        client: reqwest::Client,
        /// Servers may assign a session id on `initialize` (`Mcp-Session-Id`
        /// response header) that must be echoed on every subsequent request —
        /// part of the "Streamable HTTP" transport in the 2025-03-26 spec.
        session_id: Mutex<Option<String>>,
        /// The server's OAuth sign-in (see `oauth`), when it has one saved: its access token rides on every request.
        auth: Option<String>,
    },
    /// A connector built into the app (`connections::native`); no protocol underneath.
    Native { connector: String },
}

#[allow(missing_debug_implementations)]
pub struct McpConnection {
    inner: Inner,
    next_id: AtomicI64,
    timeout: std::time::Duration,
}

#[allow(clippy::needless_pass_by_value)]
fn jsonrpc_request(id: i64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

impl McpConnection {
    #[allow(clippy::cast_lossless)]
    pub async fn connect(config: &McpServerConfig) -> Result<Self, String> {
        let timeout = std::time::Duration::from_millis(config.timeout_ms.unwrap_or(30_000) as u64);
        let inner = match &config.transport {
            McpTransportConfig::Stdio { command, args, env } => {
                let mut cmd = crate::proc::quiet(command);
                // The server gets the user's environment minus credentials, plus the variables its own config names.
                crate::code::sandbox::scrub_env(&mut cmd);
                crate::proc::own_group(&mut cmd);
                cmd.args(args)
                    .envs(env)
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped())
                    .kill_on_drop(true);
                let mut child = cmd
                    .spawn()
                    .map_err(|e| format!("failed to spawn '{command}': {e}"))?;
                let stdin = child.stdin.take().ok_or("no stdin")?;
                let stdout = child.stdout.take().ok_or("no stdout")?;
                // What the server writes to stderr is kept in the log, so a server that fails leaves a trail.
                if let Some(stderr) = child.stderr.take() {
                    let name = config.name.clone();
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(stderr).lines();
                        let mut n = 0u32;
                        while let Ok(Some(line)) = lines.next_line().await {
                            n += 1;
                            if n <= 500 {
                                log::info!("mcp[{name}] {line}");
                            }
                        }
                    });
                }
                let pending: Arc<Mutex<HashMap<i64, oneshot::Sender<Value>>>> =
                    Arc::new(Mutex::new(HashMap::new()));
                tokio::spawn(stdio_read_loop(stdout, pending.clone()));
                let tree = crate::proc::TreeKillOnDrop { pid: child.id() };
                Inner::Stdio {
                    stdin: Mutex::new(stdin),
                    child: Mutex::new(child),
                    pending,
                    _tree: tree,
                }
            }
            McpTransportConfig::Http { url, headers } => {
                let client = reqwest::Client::builder()
                    .timeout(timeout)
                    .build()
                    .map_err(|e| e.to_string())?;
                Inner::Http {
                    url: url.clone(),
                    headers: headers.clone(),
                    client,
                    session_id: Mutex::new(None),
                    auth: config.auth.clone(),
                }
            }
            McpTransportConfig::Native { connector } => {
                return Ok(Self {
                    inner: Inner::Native {
                        connector: connector.clone(),
                    },
                    next_id: AtomicI64::new(1),
                    timeout,
                });
            }
        };
        let conn = Self {
            inner,
            next_id: AtomicI64::new(1),
            timeout,
        };

        conn.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "vivianne", "version": "0.1.0" }
            }),
        )
        .await?;
        conn.notify("notifications/initialized", json!({})).await?;
        Ok(conn)
    }

    #[allow(clippy::unused_async)]
    async fn next_id(&self) -> i64 {
        self.next_id.fetch_add(1, Ordering::SeqCst)
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id().await;
        let message = jsonrpc_request(id, method, params);
        match &self.inner {
            Inner::Stdio { stdin, pending, .. } => {
                let (tx, rx) = oneshot::channel();
                pending.lock().await.insert(id, tx);
                let mut line = serde_json::to_string(&message).map_err(|e| e.to_string())?;
                line.push('\n');
                stdin
                    .lock()
                    .await
                    .write_all(line.as_bytes())
                    .await
                    .map_err(|e| e.to_string())?;
                match tokio::time::timeout(self.timeout, rx).await {
                    Ok(Ok(v)) => extract_result(v),
                    Ok(Err(_)) => Err(format!("{method}: response channel closed")),
                    Err(_) => {
                        pending.lock().await.remove(&id);
                        Err(format!("{method}: timed out"))
                    }
                }
            }
            Inner::Http {
                url,
                headers,
                client,
                session_id,
                auth,
            } => {
                // The 2025-03-26 "Streamable HTTP" transport requires the
                // client to accept both shapes a server may reply with: a
                // plain JSON body, or a single `text/event-stream` SSE event
                // carrying the JSON-RPC response. Omitting either from
                // Accept gets a 406 from spec-compliant servers (this is the
                // exact failure real servers like mcp.deepwiki.com produce).
                let mut req = client
                    .post(url)
                    .json(&message)
                    .header("Accept", "application/json, text/event-stream");
                for (k, v) in headers {
                    req = req.header(k, v);
                }
                if let Some(sid) = session_id.lock().await.clone() {
                    req = req.header("Mcp-Session-Id", sid);
                }
                if let Some(name) = auth {
                    if let Some((k, v)) = crate::connections::auth_header(name, false).await? {
                        req = req.header(k, v);
                    } else if let Some(tokens) = super::oauth::load_tokens_for(name).await {
                        req =
                            req.header("Authorization", format!("Bearer {}", tokens.access_token));
                    }
                }
                let resp = req
                    .send()
                    .await
                    .map_err(|e| format!("{method}: request failed: {e}"))?;
                let status = resp.status();
                if status.as_u16() == 401 && auth.is_some() {
                    return Err(format!(
                        "{method}: the server's sign-in has expired or was revoked; sign in to it again in Settings → Connections"
                    ));
                }
                if let Some(sid) = resp
                    .headers()
                    .get("mcp-session-id")
                    .and_then(|v| v.to_str().ok())
                {
                    *session_id.lock().await = Some(sid.to_string());
                }
                let content_type = resp
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                let text = resp
                    .text()
                    .await
                    .map_err(|e| format!("{method}: failed to read response body: {e}"))?;
                if !status.is_success() {
                    return Err(format!("{method}: HTTP {status}: {text}"));
                }
                let body =
                    parse_mcp_body(&content_type, &text).map_err(|e| format!("{method}: {e}"))?;
                extract_result(body)
            }
            Inner::Native { .. } => {
                Err(format!("{method}: not available for a built-in connector"))
            }
        }
    }

    async fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        let message = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        match &self.inner {
            Inner::Stdio { stdin, .. } => {
                let mut line = serde_json::to_string(&message).map_err(|e| e.to_string())?;
                line.push('\n');
                stdin
                    .lock()
                    .await
                    .write_all(line.as_bytes())
                    .await
                    .map_err(|e| e.to_string())
            }
            Inner::Http {
                url,
                headers,
                client,
                session_id,
                auth,
            } => {
                let mut req = client
                    .post(url)
                    .json(&message)
                    .header("Accept", "application/json, text/event-stream");
                for (k, v) in headers {
                    req = req.header(k, v);
                }
                if let Some(sid) = session_id.lock().await.clone() {
                    req = req.header("Mcp-Session-Id", sid);
                }
                if let Some(name) = auth {
                    if let Some((k, v)) = crate::connections::auth_header(name, false).await? {
                        req = req.header(k, v);
                    } else if let Some(tokens) = super::oauth::load_tokens_for(name).await {
                        req =
                            req.header("Authorization", format!("Bearer {}", tokens.access_token));
                    }
                }
                let resp = req.send().await.map_err(|e| e.to_string())?;
                // A notification gets a bare 202 Accepted with no body per
                // spec — never try to parse a response body here.
                if !resp.status().is_success() {
                    let status = resp.status();
                    let text = resp.text().await.unwrap_or_default();
                    return Err(format!("HTTP {status}: {text}"));
                }
                Ok(())
            }
            Inner::Native { .. } => Ok(()),
        }
    }

    pub async fn list_tools(&self) -> Result<Vec<McpToolDef>, String> {
        if let Inner::Native { connector } = &self.inner {
            return Ok(crate::connections::native::tools(connector));
        }
        let result = self.request("tools/list", json!({})).await?;
        let tools = result.get("tools").cloned().unwrap_or(json!([]));
        serde_json::from_value(tools).map_err(|e| format!("bad tools/list response: {e}"))
    }

    #[allow(clippy::redundant_closure_for_method_calls)]
    pub async fn call_tool(&self, tool_name: &str, arguments: Value) -> Result<String, String> {
        if let Inner::Native { connector } = &self.inner {
            let fields = crate::connections::native_fields(connector).await;
            return crate::connections::native::call(connector, &fields, tool_name, &arguments)
                .await;
        }
        let result = self
            .request(
                "tools/call",
                json!({ "name": tool_name, "arguments": arguments }),
            )
            .await?;
        // MCP tool results are `{ content: [{type: "text", text: "..."}], isError?: bool }`.
        let is_error = result
            .get("isError")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let text = result
            .get("content")
            .and_then(|c| c.as_array())
            .map(|items| content_text(items))
            .unwrap_or_default();
        if is_error {
            Err(if text.is_empty() {
                "tool call failed".to_string()
            } else {
                text
            })
        } else {
            Ok(text)
        }
    }

    pub async fn close(&self) {
        if let Inner::Stdio { child, .. } = &self.inner {
            let _ = child.lock().await.kill().await;
        }
    }
}

/// Parse a Streamable-HTTP response body, which may be plain JSON or a
/// single SSE `data:` event carrying the JSON-RPC message — servers are
/// free to pick either shape for a unary request/response exchange.
fn parse_mcp_body(content_type: &str, text: &str) -> Result<Value, String> {
    if content_type.contains("text/event-stream") {
        parse_sse_json(text).ok_or_else(|| "no parseable data event in SSE response".to_string())
    } else {
        serde_json::from_str(text).map_err(|e| {
            format!("bad response body: {e} (content-type: {content_type:?}, body: {text:?})")
        })
    }
}

/// Extract the first complete JSON payload from an SSE event stream's
/// `data:` lines. Multiple `data:` lines within one event are joined with
/// `\n` per the SSE spec before parsing.
fn parse_sse_json(text: &str) -> Option<Value> {
    let mut data_lines: Vec<&str> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("data:") {
            data_lines.push(rest.trim_start());
        } else if line.trim().is_empty() && !data_lines.is_empty() {
            if let Ok(v) = serde_json::from_str::<Value>(&data_lines.join("\n")) {
                return Some(v);
            }
            data_lines.clear();
        }
    }
    if data_lines.is_empty() {
        None
    } else {
        serde_json::from_str::<Value>(&data_lines.join("\n")).ok()
    }
}

#[allow(clippy::needless_pass_by_value)]
fn extract_result(message: Value) -> Result<Value, String> {
    if let Some(error) = message.get("error") {
        let msg = error
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("unknown MCP error");
        return Err(msg.to_string());
    }
    Ok(message.get("result").cloned().unwrap_or(Value::Null))
}

/// A tool result's content as text. Text blocks are kept; anything else (an image, audio, an embedded resource) is named with its type
/// and size instead of disappearing, and an embedded resource's own text is included.
#[allow(clippy::map_unwrap_or)]
pub(crate) fn content_text(items: &[Value]) -> String {
    items
        .iter()
        .filter_map(|item| match item.get("type").and_then(|t| t.as_str()) {
            Some("text") => item.get("text").and_then(|t| t.as_str()).map(String::from),
            Some(kind @ ("image" | "audio")) => {
                let mime = item
                    .get("mimeType")
                    .and_then(|m| m.as_str())
                    .unwrap_or("unknown type");
                let bytes = item
                    .get("data")
                    .and_then(|d| d.as_str())
                    .map(|d| d.len() * 3 / 4)
                    .unwrap_or(0);
                Some(format!(
                    "[{kind} ({mime}, about {bytes} bytes) returned by the tool; not shown]"
                ))
            }
            Some("resource") => {
                let r = item.get("resource");
                let uri = r
                    .and_then(|r| r.get("uri"))
                    .and_then(|u| u.as_str())
                    .unwrap_or("?");
                Some(
                    match r.and_then(|r| r.get("text")).and_then(|t| t.as_str()) {
                        Some(t) => format!("[resource {uri}]\n{t}"),
                        None => format!("[resource {uri}: binary, not shown]"),
                    },
                )
            }
            Some("resource_link") => item
                .get("uri")
                .and_then(|u| u.as_str())
                .map(|u| format!("[resource link: {u}]")),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod content_tests {
    use super::content_text;
    use serde_json::json;

    #[test]
    fn non_text_content_is_named_instead_of_dropped() {
        let out = content_text(&[
            json!({ "type": "text", "text": "done" }),
            json!({ "type": "image", "mimeType": "image/png", "data": "AAAA" }),
            json!({ "type": "resource", "resource": { "uri": "file:///a.txt", "text": "hello" } }),
            json!({ "type": "resource", "resource": { "uri": "file:///b.bin", "blob": "AAAA" } }),
            json!({ "type": "resource_link", "uri": "https://x" }),
        ]);
        assert_eq!(
            out,
            "done\n[image (image/png, about 3 bytes) returned by the tool; not shown]\n[resource file:///a.txt]\nhello\n[resource file:///b.bin: binary, not shown]\n[resource link: https://x]"
        );
    }
}

#[allow(clippy::redundant_closure_for_method_calls)]
async fn stdio_read_loop(
    stdout: tokio::process::ChildStdout,
    pending: Arc<Mutex<HashMap<i64, oneshot::Sender<Value>>>>,
) {
    let mut reader = BufReader::new(stdout).lines();
    loop {
        match reader.next_line().await {
            Ok(Some(line)) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(message) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };
                // The server's tool list changed: the next turn reads it again.
                if message.get("method").and_then(|m| m.as_str())
                    == Some("notifications/tools/list_changed")
                {
                    super::tools_changed();
                    continue;
                }
                if let Some(id) = message.get("id").and_then(|v| v.as_i64()) {
                    if let Some(tx) = pending.lock().await.remove(&id) {
                        let _ = tx.send(message);
                    }
                }
            }
            _ => return,
        }
    }
}

#[cfg(test)]
mod server_tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    /// A one-file MCP server over HTTP: answers `initialize`, `tools/list` and `tools/call`, the second one as an
    /// event stream, as some real servers do.
    async fn serve(listener: TcpListener) {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                // The headers and the body can arrive in separate reads: read until the body is all there.
                let mut request = String::new();
                let mut chunk = vec![0u8; 4096];
                loop {
                    let Ok(n) = stream.read(&mut chunk).await else {
                        return;
                    };
                    if n == 0 {
                        break;
                    }
                    request.push_str(&String::from_utf8_lossy(&chunk[..n]));
                    let Some((head, body)) = request.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let wanted = head
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|v| v.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if body.len() >= wanted {
                        break;
                    }
                }
                let body = request.split_once("\r\n\r\n").map_or("", |(_, body)| body);
                let message: Value = serde_json::from_str(body).unwrap_or_default();
                let id = message["id"].clone();
                let (kind, payload) = match message["method"].as_str() {
                    Some("initialize") => (
                        "application/json",
                        json!({ "jsonrpc": "2.0", "id": id, "result": { "protocolVersion": "2025-06-18", "capabilities": {} } }),
                    ),
                    Some("tools/list") => (
                        "text/event-stream",
                        json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": [{ "name": "echo", "description": "Says it back", "inputSchema": { "type": "object", "properties": { "text": { "type": "string" } } } }] } }),
                    ),
                    Some("tools/call") => (
                        "application/json",
                        json!({ "jsonrpc": "2.0", "id": id, "result": { "content": [{ "type": "text", "text": format!("heard {}", message["params"]["arguments"]["text"].as_str().unwrap_or_default()) }] } }),
                    ),
                    _ => ("application/json", json!({})),
                };
                let text = if kind == "text/event-stream" {
                    format!(
                        "event: message
data: {payload}

"
                    )
                } else {
                    payload.to_string()
                };
                let status = if message["method"]
                    .as_str()
                    .is_some_and(|m| m.starts_with("notifications/"))
                {
                    "202 Accepted"
                } else {
                    "200 OK"
                };
                let reply = format!(
                    "HTTP/1.1 {status}
Content-Type: {kind}
Content-Length: {}
Connection: close

{text}",
                    text.len()
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            });
        }
    }

    #[tokio::test]
    async fn a_remote_server_is_connected_listed_and_called_whichever_shape_it_answers_in() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let url = format!("http://{}/mcp", listener.local_addr().expect("an address"));
        tokio::spawn(serve(listener));
        let config = McpServerConfig {
            name: "mock".into(),
            transport: McpTransportConfig::Http {
                url,
                headers: HashMap::new(),
            },
            timeout_ms: Some(5_000),
            auth: None,
            allowed_tools: None,
        };
        let connection = McpConnection::connect(&config).await.expect("connects");
        let tools = connection.list_tools().await.expect("lists");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "echo");
        assert_eq!(
            connection
                .call_tool("echo", json!({ "text": "hi" }))
                .await
                .as_deref(),
            Ok("heard hi")
        );
    }
}
