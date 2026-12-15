//! Tests for `client.rs`.

use super::*;

#[test]
fn pushed_diagnostics_are_added_to_pulled_ones_without_repeats() {
    let d = |line: u32, msg: &str| Diagnostic {
        range: crate::lsp::Range { start: crate::lsp::Position { line, character: 0 }, end: crate::lsp::Position { line, character: 1 } },
        severity: Some(1),
        message: msg.into(),
        source: None,
        code: None,
    };
    let merged = merge_diagnostics(vec![d(1, "a"), d(2, "b")], vec![d(2, "b"), d(3, "c"), d(1, "different")]);
    assert_eq!(merged, vec![d(1, "a"), d(2, "b"), d(3, "c"), d(1, "different")]);
    assert_eq!(merge_diagnostics(vec![], vec![d(1, "a")]), vec![d(1, "a")]);
    assert_eq!(merge_diagnostics(vec![d(1, "a")], vec![]), vec![d(1, "a")]);
}
use tokio::io::{duplex, DuplexStream};

/// A client wired to an in-memory "server" end the test drives by hand.
fn wired() -> (Arc<LspClient>, DuplexStream) {
    let (client_end, server_end) = duplex(1 << 20);
    let (r, w) = tokio::io::split(client_end);
    (LspClient::over(Box::new(r), Box::new(w), None, &std::env::temp_dir().to_string_lossy(), json!({ "python": { "analysis": { "mode": "strict" } }, "flat.key": 5 })), server_end)
}

async fn send(server: &mut DuplexStream, v: Value) {
    let body = v.to_string();
    server.write_all(format!("Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
}

async fn recv(server: &mut DuplexStream) -> Value {
    let mut r = BufReader::new(server);
    match read_frame(&mut r).await {
        Frame::Message(m) => m,
        _ => panic!("no frame"),
    }
}

#[tokio::test]
async fn a_json_rpc_error_reaches_the_caller_as_an_error() {
    let (client, mut server) = wired();
    let c = client.clone();
    let call = tokio::spawn(async move { c.request("textDocument/hover", json!({})).await });
    let req = recv(&mut server).await;
    send(&mut server, json!({ "jsonrpc": "2.0", "id": req["id"], "error": { "code": -32603, "message": "boom" } })).await;
    let r = call.await.unwrap();
    assert!(r.unwrap_err().contains("boom"));
}

#[tokio::test]
async fn server_requests_are_answered_with_the_clients_settings() {
    let (_client, mut server) = wired();
    // Dotted sections are looked up; an unknown one is null; no section is the whole of it.
    send(&mut server, json!({ "jsonrpc": "2.0", "id": 7, "method": "workspace/configuration", "params": { "items": [{ "section": "python.analysis.mode" }, { "section": "nothing.here" }, { "section": "flat.key" }] } })).await;
    let a = recv(&mut server).await;
    assert_eq!((a["id"].clone(), a["result"].clone()), (json!(7), json!(["strict", null, 5])));
    send(&mut server, json!({ "jsonrpc": "2.0", "id": 8, "method": "workspace/applyEdit", "params": {} })).await;
    assert_eq!(recv(&mut server).await["result"]["applied"], false);
    send(&mut server, json!({ "jsonrpc": "2.0", "id": 9, "method": "weird/thing" })).await;
    assert_eq!(recv(&mut server).await["error"]["code"], -32601);
    send(&mut server, json!({ "jsonrpc": "2.0", "id": 11, "method": "window/showDocument", "params": {} })).await;
    assert_eq!(recv(&mut server).await["result"]["success"], false);
    send(&mut server, json!({ "jsonrpc": "2.0", "id": 12, "method": "workspace/semanticTokens/refresh" })).await;
    assert!(recv(&mut server).await["result"].is_null());
    for method in ["window/workDoneProgress/create", "client/registerCapability"] {
        send(&mut server, json!({ "jsonrpc": "2.0", "id": 10, "method": method, "params": {} })).await;
        assert!(recv(&mut server).await.get("error").is_none(), "{method} is accepted");
    }
}

#[tokio::test]
async fn a_server_requested_edit_is_applied_inside_the_workspace_and_refused_outside() {
    let (_client, mut server) = wired();
    let inside = temp_file("one two");
    let edit = |p: &str| json!({ "changes": { path_to_uri(p): [{ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 3 } }, "newText": "1" }] } });
    send(&mut server, json!({ "jsonrpc": "2.0", "id": 1, "method": "workspace/applyEdit", "params": { "edit": edit(&inside) } })).await;
    assert_eq!(recv(&mut server).await["result"]["applied"], true);
    assert_eq!(std::fs::read_to_string(&inside).unwrap(), "1 two");
    let outside = std::path::PathBuf::from("/definitely-elsewhere/a.txt");
    send(&mut server, json!({ "jsonrpc": "2.0", "id": 2, "method": "workspace/applyEdit", "params": { "edit": edit(&outside.to_string_lossy()) } })).await;
    let r = recv(&mut server).await;
    assert_eq!(r["result"]["applied"], false);
    assert!(r["result"]["failureReason"].as_str().unwrap().contains("outside the workspace"), "{r}");
    std::fs::remove_file(&inside).ok();
}

#[tokio::test]
async fn dropping_a_waiting_request_cancels_it_at_the_server() {
    let (client, mut server) = scripted();
    let c = client.clone();
    let call = tokio::spawn(async move { c.request("textDocument/hover", json!({})).await });
    let req = server.recv_method("textDocument/hover").await;
    call.abort(); // the turn was stopped
    let cancel = server.recv_method("$/cancelRequest").await;
    assert_eq!(cancel["params"]["id"], req["id"]);
    assert!(client.pending.lock().await.is_empty(), "nothing is left waiting");
}

#[test]
fn config_sections_are_dotted_paths() {
    let s = json!({ "a": { "b": 1 }, "c.d": 2 });
    assert_eq!(config_section(&s, "a.b"), json!(1));
    assert_eq!(config_section(&s, "c.d"), json!(2));
    assert_eq!(config_section(&s, "a.x"), Value::Null);
    assert_eq!(config_section(&s, ""), s);
}

#[tokio::test]
async fn diagnostics_are_found_however_the_server_spells_the_uri() {
    let (client, mut server) = wired();
    send(&mut server, json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": { "uri": "file:///c%3A/Users/x/Project%20Versa/a.ts", "diagnostics": [{ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 } }, "severity": 1, "message": "bad" }] } })).await;
    for _ in 0..50 {
        if client.diagnostics.lock().await.contains_key(&path_key(r"C:\Users\x\Project Versa\a.ts")) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("diagnostics never matched the path");
}

#[tokio::test]
async fn an_oversized_message_closes_the_connection_and_fails_waiters() {
    let (client, mut server) = wired();
    let c = client.clone();
    let call = tokio::spawn(async move { c.request("textDocument/hover", json!({})).await });
    let _ = recv(&mut server).await;
    server.write_all(format!("Content-Length: {}\r\n\r\n", MAX_BODY_BYTES + 1).as_bytes()).await.unwrap();
    let r = tokio::time::timeout(std::time::Duration::from_secs(5), call).await.expect("waiter freed").unwrap();
    assert!(r.unwrap_err().contains("closed"));
    assert!(client.is_closed());
}

#[tokio::test]
async fn unreadable_files_are_not_sent_as_empty_documents() {
    let (client, _server) = wired();
    assert!(client.touch_file("/definitely/not/here.rs").await.is_err());
}

// ── A0 / A2: a scripted server, and diagnostics for the text that was sent ──

/// The server's end of a client under test, keeping what it has read between frames.
struct Server {
    r: BufReader<tokio::io::ReadHalf<DuplexStream>>,
    w: tokio::io::WriteHalf<DuplexStream>,
}

impl Server {
    async fn recv(&mut self) -> Value {
        match tokio::time::timeout(Duration::from_secs(5), read_frame(&mut self.r)).await.expect("the client sent nothing") {
            Frame::Message(m) => m,
            _ => panic!("no frame"),
        }
    }

    /// The next message that is this method, skipping others.
    async fn recv_method(&mut self, method: &str) -> Value {
        loop {
            let m = self.recv().await;
            if m["method"] == method {
                return m;
            }
        }
    }

    async fn send(&mut self, v: Value) {
        let body = v.to_string();
        self.w.write_all(format!("Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
    }

    async fn publish(&mut self, path: &str, version: Option<i64>, messages: &[&str]) {
        let items: Vec<Value> = messages.iter().map(|m| json!({ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 } }, "severity": 1, "message": m })).collect();
        let mut params = json!({ "uri": path_to_uri(path), "diagnostics": items });
        if let Some(v) = version {
            params["version"] = json!(v);
        }
        self.send(json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": params })).await;
    }
}

fn scripted() -> (Arc<LspClient>, Server) {
    let (client_end, server_end) = duplex(1 << 20);
    let (r, w) = tokio::io::split(client_end);
    let (sr, sw) = tokio::io::split(server_end);
    (LspClient::over(Box::new(r), Box::new(w), None, &std::env::temp_dir().to_string_lossy(), Value::Null), Server { r: BufReader::new(sr), w: sw })
}

fn temp_file(text: &str) -> String {
    let p = std::env::temp_dir().join(format!("viv-lsp-{}.rs", uuid::Uuid::new_v4()));
    std::fs::write(&p, text).unwrap();
    p.to_string_lossy().into_owned()
}

async fn wait_for_publish(client: &LspClient, path: &str) {
    for _ in 0..100 {
        if client.diagnostics.lock().await.contains_key(&path_key(path)) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the publish never arrived");
}

#[tokio::test]
async fn after_an_edit_only_a_report_for_the_new_text_counts() {
    let path = temp_file("fn a() {}");
    let (client, mut server) = scripted();
    let first = client.touch_file(&path).await.unwrap();
    assert_eq!(first.version, 1);
    let opened = server.recv_method("textDocument/didOpen").await;
    assert_eq!(opened["params"]["textDocument"]["version"], 1);
    server.publish(&path, Some(1), &["old error"]).await;
    let report = client.fresh_report(&path, &first, Duration::from_secs(2)).await.expect("the report for version 1");
    assert_eq!(report[0].message, "old error");

    // An edit makes version 2. Version 1's report is what the server said about text that is gone.
    std::fs::write(&path, "fn b() {}").unwrap();
    let second = client.touch_file(&path).await.unwrap();
    assert_eq!(second.version, 2);
    assert!(client.fresh_report(&path, &second, Duration::from_millis(300)).await.is_none(), "a stale report must not read as the answer");
    let changed = server.recv_method("textDocument/didChange").await;
    assert_eq!(changed["params"]["textDocument"]["version"], 2);
    server.publish(&path, Some(2), &[]).await;
    let report = client.fresh_report(&path, &second, Duration::from_secs(2)).await.expect("the report for version 2");
    assert!(report.is_empty(), "the error is fixed: {report:?}");
    std::fs::remove_file(&path).ok();
}

#[tokio::test]
async fn a_publish_with_no_version_counts_only_after_the_edit_and_once_it_has_settled() {
    let path = temp_file("x");
    let (client, mut server) = scripted();
    // Published before the edit: about older text.
    server.publish(&path, None, &["before the edit"]).await;
    wait_for_publish(&client, &path).await;
    let mark = client.touch_file(&path).await.unwrap();
    assert!(client.fresh_report(&path, &mark, Duration::from_millis(400)).await.is_none(), "older than the edit");

    server.publish(&path, None, &["after the edit"]).await;
    let at = Instant::now();
    let report = client.fresh_report(&path, &mark, Duration::from_secs(3)).await.expect("the settled publish");
    assert_eq!(report[0].message, "after the edit");
    assert!(at.elapsed() >= Duration::from_millis(200), "taken only once nothing newer followed it: {:?}", at.elapsed());
    std::fs::remove_file(&path).ok();
}

#[tokio::test]
async fn a_young_servers_empty_publish_is_not_taken_for_no_problems() {
    let path = temp_file("x");
    let (client, mut server) = scripted();
    let mark = client.touch_file(&path).await.unwrap();
    server.publish(&path, None, &[]).await;
    assert!(client.fresh_report(&path, &mark, Duration::from_millis(800)).await.is_none(), "it may only mean the server has not looked yet");
    // The same publish with a version is a real answer.
    server.publish(&path, Some(mark.version), &[]).await;
    assert_eq!(client.fresh_report(&path, &mark, Duration::from_secs(2)).await.map(|r| r.len()), Some(0));
    std::fs::remove_file(&path).ok();
}

#[tokio::test]
async fn a_server_that_can_be_asked_is_asked_and_asked_again_when_it_was_busy() {
    let path = temp_file("x");
    let (client, mut server) = scripted();
    *client.capabilities.lock().await = json!({ "diagnosticProvider": { "interFileDependencies": false } });
    let mark = client.touch_file(&path).await.unwrap();
    let (c, p) = (client.clone(), path.clone());
    let ask = tokio::spawn(async move { c.fresh_report(&p, &mark, Duration::from_secs(3)).await });
    let busy = server.recv_method("textDocument/diagnostic").await;
    assert_eq!(busy["params"]["textDocument"]["uri"], path_to_uri(&path));
    server.send(json!({ "jsonrpc": "2.0", "id": busy["id"], "error": { "code": -32801, "message": "content modified" } })).await;
    let again = server.recv_method("textDocument/diagnostic").await;
    server
        .send(json!({ "jsonrpc": "2.0", "id": again["id"], "result": { "kind": "full", "items": [{ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 } }, "severity": 1, "message": "pulled" }] } }))
        .await;
    let report = ask.await.unwrap().expect("the pulled report");
    assert_eq!(report[0].message, "pulled");
    // What was pulled is kept, so a later "unchanged" has something to stand on.
    assert_eq!(client.diagnostics.lock().await.get(&path_key(&path)).map(|p| p.items.len()), Some(1));
    std::fs::remove_file(&path).ok();
}

#[tokio::test]
async fn a_server_that_declines_to_answer_is_waited_on_for_its_publish() {
    let path = temp_file("x");
    let (client, mut server) = scripted();
    *client.capabilities.lock().await = json!({ "diagnosticProvider": {} });
    let mark = client.touch_file(&path).await.unwrap();
    let (c, p) = (client.clone(), path.clone());
    let ask = tokio::spawn(async move { c.fresh_report(&p, &mark, Duration::from_secs(3)).await });
    let pull = server.recv_method("textDocument/diagnostic").await;
    server.send(json!({ "jsonrpc": "2.0", "id": pull["id"], "result": null })).await;
    server.publish(&path, Some(mark.version), &["pushed"]).await;
    let report = ask.await.unwrap().expect("the pushed report");
    assert_eq!(report[0].message, "pushed");
    std::fs::remove_file(&path).ok();
}

#[test]
fn what_makes_a_publish_fresh() {
    let now = Instant::now();
    let long_ago = now - Duration::from_secs(5);
    let publish = |version: Option<i64>, seq: u64, empty: bool, at: Instant| Published {
        items: if empty { Vec::new() } else { vec![Diagnostic { range: super::super::Range { start: super::super::Position { line: 0, character: 0 }, end: super::super::Position { line: 0, character: 1 } }, severity: Some(1), message: "m".into(), source: None, code: None }] },
        version,
        seq,
        at,
    };
    let mark = SyncMark { version: 3, seq: 10 };
    let old = Duration::from_secs(60);
    let young = Duration::from_secs(1);
    // Versioned: the edit's version or a later one.
    assert!(is_fresh(&publish(Some(3), 11, false, now), &mark, old, now));
    assert!(is_fresh(&publish(Some(4), 11, false, now), &mark, old, now), "a later edit's report covers this one");
    assert!(!is_fresh(&publish(Some(2), 11, false, now), &mark, old, now), "an earlier version");
    // Unversioned: after the edit, settled, and not a cold server's empty publish.
    assert!(is_fresh(&publish(None, 11, false, long_ago), &mark, old, now));
    assert!(!is_fresh(&publish(None, 10, false, long_ago), &mark, old, now), "not after the edit");
    assert!(!is_fresh(&publish(None, 11, false, now), &mark, old, now), "not settled yet");
    assert!(!is_fresh(&publish(None, 11, true, long_ago), &mark, young, now), "a young server's empty publish");
    assert!(is_fresh(&publish(None, 11, true, long_ago), &mark, old, now), "an old server's empty publish is a clean file");
    assert!(is_fresh(&publish(None, 11, false, long_ago), &mark, young, now), "a young server's non-empty publish is real");
}

#[tokio::test]
async fn a_request_that_waits_keeps_the_client_from_being_idle() {
    let (client, mut server) = scripted();
    assert!(!client.is_idle(Duration::from_secs(60)), "just made");
    let c = client.clone();
    let call = tokio::spawn(async move { c.request("textDocument/hover", json!({})).await });
    let req = server.recv_method("textDocument/hover").await;
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert!(!client.is_idle(Duration::ZERO), "a request is waiting: never idle, however short the window");
    server.send(json!({ "jsonrpc": "2.0", "id": req["id"], "result": null })).await;
    call.await.unwrap().unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert!(client.is_idle(Duration::from_millis(10)), "quiet once it settled");
}

#[tokio::test]
async fn content_modified_is_asked_again_once() {
    let (client, mut server) = scripted();
    let c = client.clone();
    let call = tokio::spawn(async move { c.request("textDocument/references", json!({})).await });
    let first = server.recv_method("textDocument/references").await;
    server.send(json!({ "jsonrpc": "2.0", "id": first["id"], "error": { "code": -32801, "message": "content modified" } })).await;
    let second = server.recv_method("textDocument/references").await;
    server.send(json!({ "jsonrpc": "2.0", "id": second["id"], "result": [1] })).await;
    assert_eq!(call.await.unwrap().unwrap(), json!([1]));
}

#[tokio::test]
async fn progress_tokens_say_whether_the_server_is_still_loading() {
    let (client, mut server) = scripted();
    server.send(json!({ "jsonrpc": "2.0", "method": "$/progress", "params": { "token": "idx", "value": { "kind": "begin" } } })).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!client.wait_until_loaded(Duration::from_millis(150)).await, "still indexing");
    server.send(json!({ "jsonrpc": "2.0", "method": "$/progress", "params": { "token": "idx", "value": { "kind": "end" } } })).await;
    assert!(client.wait_until_loaded(Duration::from_secs(2)).await);
}

#[tokio::test]
async fn a_dying_servers_last_words_reach_the_waiting_caller() {
    let (client, mut server) = scripted();
    client.stderr.lock().unwrap().push_back("thread 'main' panicked: oom".into());
    let c = client.clone();
    let call = tokio::spawn(async move { c.request("textDocument/hover", json!({})).await });
    let _ = server.recv_method("textDocument/hover").await;
    drop(server);
    let e = tokio::time::timeout(Duration::from_secs(5), call).await.expect("freed").unwrap().unwrap_err();
    assert!(e.contains("panicked: oom"), "{e}");
}
