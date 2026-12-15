//! Part of `client.rs`.

use super::*;

pub(crate) enum Frame {
    Message(Value),
    Eof,
    Fault(String),
}

pub(crate) async fn read_frame<R: AsyncRead + Unpin>(reader: &mut BufReader<R>) -> Frame {
    let mut content_length: Option<usize> = None;
    let mut header_bytes = 0u64;
    loop {
        let mut line = String::new();
        let n = match (&mut *reader).take(MAX_HEADER_BYTES - header_bytes + 1).read_line(&mut line).await {
            Ok(0) => return Frame::Eof,
            Ok(n) => n as u64,
            Err(_) => return Frame::Eof,
        };
        header_bytes += n;
        if header_bytes > MAX_HEADER_BYTES || !line.ends_with('\n') {
            return Frame::Fault("header section too large".into());
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
            match rest.trim().parse::<usize>() {
                Ok(v) => content_length = Some(v),
                Err(_) => return Frame::Fault("bad Content-Length".into()),
            }
        }
    }
    let Some(len) = content_length else { return Frame::Fault("message without Content-Length".into()) };
    if len > MAX_BODY_BYTES {
        return Frame::Fault(format!("message of {len} bytes is over the {MAX_BODY_BYTES} byte limit"));
    }
    let mut buf = vec![0u8; len];
    if reader.read_exact(&mut buf).await.is_err() {
        return Frame::Eof;
    }
    match serde_json::from_slice::<Value>(&buf) {
        Ok(v) => Frame::Message(v),
        Err(e) => Frame::Fault(format!("invalid JSON: {e}")),
    }
}

/// Whether a publish answers the text sent at `mark`. A versioned one must name that version (or a later one); an unversioned one must have
/// come after the edit, have settled, and not be a cold server's empty "nothing yet".
pub(super) fn is_fresh(p: &Published, mark: &SyncMark, server_age: Duration, now: Instant) -> bool {
    match p.version {
        Some(v) => v >= mark.version,
        None => p.seq > mark.seq && now.saturating_duration_since(p.at) >= SETTLE && !(p.items.is_empty() && server_age < COLD_PUBLISH),
    }
}

/// `pulled` followed by whatever in `pushed` it does not already say (same range, severity, message and code).
pub(crate) fn merge_diagnostics(mut pulled: Vec<Diagnostic>, pushed: Vec<Diagnostic>) -> Vec<Diagnostic> {
    for d in pushed {
        if !pulled.contains(&d) {
            pulled.push(d);
        }
    }
    pulled
}

pub(super) async fn read_loop(read: Box<dyn AsyncRead + Unpin + Send>, shared: Shared, closed: Arc<AtomicBool>) {
    let mut reader = BufReader::new(read);
    let pending = shared.pending.clone();
    let stderr = shared.stderr.clone();
    loop {
        match read_frame(&mut reader).await {
            Frame::Message(m) => dispatch(m, &shared).await,
            Frame::Eof => break,
            Frame::Fault(why) => {
                log::warn!("lsp: closing the connection: {why}");
                break;
            }
        }
    }
    closed.store(true, Ordering::SeqCst);
    // Whoever is still waiting gets an answer instead of a timeout.
    // With what it said on stderr, so a crash explains itself.
    let said = stderr.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect::<Vec<_>>().join(" | ");
    let why = if said.is_empty() { "the language server closed the connection".to_string() } else { format!("the language server closed the connection: {said}") };
    for (_, tx) in pending.lock().await.drain() {
        let _ = tx.send(Err(why.clone()));
    }
}

pub(super) async fn dispatch(message: Value, shared: &Shared) {
    let (writer, pending, diagnostics, publishes) = (&shared.writer, &shared.pending, &shared.diagnostics, &*shared.publishes);
    let method = message.get("method").and_then(|m| m.as_str());
    let id = message.get("id").cloned().filter(|v| !v.is_null());
    match (method, id) {
        // The server asking us something: always answer.
        (Some(method), Some(id)) => {
            let reply = match method {
                "workspace/configuration" => {
                    let items = message.pointer("/params/items").and_then(|i| i.as_array()).cloned().unwrap_or_default();
                    let answers: Vec<Value> = items.iter().map(|i| config_section(&shared.settings, i.get("section").and_then(|s| s.as_str()).unwrap_or(""))).collect();
                    json!({ "jsonrpc": "2.0", "id": id, "result": answers })
                }
                // An edit a server asks for (a code action it runs itself) is applied only inside the workspace, all or nothing.
                "workspace/applyEdit" => {
                    let result = match message.pointer("/params/edit") {
                        None => json!({ "applied": false, "failureReason": "no edit was sent" }),
                        Some(edit) => match crate::lsp::edits::apply_workspace_edit(&shared.root, edit).await {
                            Ok(_) => json!({ "applied": true }),
                            Err(why) => json!({ "applied": false, "failureReason": why }),
                        },
                    };
                    json!({ "jsonrpc": "2.0", "id": id, "result": result })
                }
                "workspace/workspaceFolders" => json!({ "jsonrpc": "2.0", "id": id, "result": [{ "uri": path_to_uri(&shared.root), "name": std::path::Path::new(&shared.root).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() }] }),
                "window/showDocument" => json!({ "jsonrpc": "2.0", "id": id, "result": { "success": false } }),
                "window/workDoneProgress/create" | "client/registerCapability" | "client/unregisterCapability" | "window/showMessageRequest" => json!({ "jsonrpc": "2.0", "id": id, "result": null }),
                m if m.starts_with("workspace/") && m.ends_with("/refresh") => json!({ "jsonrpc": "2.0", "id": id, "result": null }),
                _ => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "method not supported" } }),
            };
            let _ = write_frame(writer, &reply).await;
        }
        // An answer to one of ours.
        (None, Some(id)) => {
            if let Some(i) = id.as_i64() {
                if let Some(tx) = pending.lock().await.remove(&i) {
                    let outcome = match message.get("error") {
                        Some(e) => Err(format!("{} (code {})", e.get("message").and_then(|m| m.as_str()).unwrap_or("server error"), e.get("code").map(|c| c.to_string()).unwrap_or_default())),
                        None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
                    };
                    let _ = tx.send(outcome);
                }
            }
        }
        (Some("$/progress"), None) => {
            let token = message.pointer("/params/token").map(|t| t.to_string()).unwrap_or_default();
            match message.pointer("/params/value/kind").and_then(|k| k.as_str()) {
                Some("begin") => {
                    shared.progress.lock().unwrap_or_else(|e| e.into_inner()).insert(token);
                }
                Some("end") => {
                    shared.progress.lock().unwrap_or_else(|e| e.into_inner()).remove(&token);
                }
                _ => {}
            }
        }
        (Some("textDocument/publishDiagnostics"), None) => {
            let Some(params) = message.get("params") else { return };
            let Some(uri) = params.get("uri").and_then(|v| v.as_str()) else { return };
            let items: Vec<Diagnostic> = params.get("diagnostics").and_then(|d| serde_json::from_value(d.clone()).ok()).unwrap_or_default();
            let version = params.get("version").and_then(|v| v.as_i64());
            let seq = publishes.fetch_add(1, Ordering::SeqCst) + 1;
            diagnostics.lock().await.insert(path_key(uri), Published { items, version, seq, at: Instant::now() });
        }
        _ => {}
    }
}
