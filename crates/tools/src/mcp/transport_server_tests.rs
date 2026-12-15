//! Tests for `transport.rs`.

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
