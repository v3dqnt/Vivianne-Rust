//! Tests for `session.rs`.

use super::super::client::testing::*;
use super::*;

/// A session started against a scripted adapter that stops at the program's start, with the requests the adapter saw in order.
async fn started(caps: Value, breakpoints: Vec<(String, u32, Option<String>)>) -> (Arc<Session>, Adapter, Vec<String>) {
    let (client, events, mut adapter) = scripted();
    let script = tokio::spawn(async move {
        let mut seen = Vec::new();
        let init = adapter.expect("initialize").await;
        seen.push("initialize".to_string());
        adapter.respond(&init, caps).await;
        let launch = adapter.expect("launch").await;
        seen.push("launch".into());
        adapter.event("initialized", json!({})).await;
        let files: std::collections::BTreeSet<String> = breakpoints_files(&breakpoints);
        for _ in files {
            let set = adapter.expect("setBreakpoints").await;
            seen.push("setBreakpoints".into());
            let list = set["arguments"]["breakpoints"].as_array().cloned().unwrap_or_default();
            let answers: Vec<Value> = list.iter().enumerate().map(|(i, b)| json!({ "id": 10 + i, "verified": true, "line": b["line"] })).collect();
            adapter.respond(&set, json!({ "breakpoints": answers })).await;
        }
        let done = adapter.expect("configurationDone").await;
        seen.push("configurationDone".into());
        adapter.respond(&done, Value::Null).await;
        adapter.respond(&launch, Value::Null).await;
        adapter.event("stopped", json!({ "reason": "entry", "threadId": 1 })).await;
        let trace = adapter.expect("stackTrace").await;
        seen.push("stackTrace".into());
        adapter.respond(&trace, json!({ "stackFrames": [{ "id": 100, "name": "main", "source": { "path": "/w/app.py" }, "line": 1, "column": 1 }], "totalFrames": 1 })).await;
        (adapter, seen)
    });
    let session = Session::start(spec("debug-t", "mock", false, "/w/app.py", json!({ "program": "/w/app.py" }), breakpoints_arg()), client, events).await.expect("a session");
    let (adapter, seen) = script.await.unwrap();
    (session, adapter, seen)
}

fn spec(id: &str, adapter: &str, children: bool, program: &str, request_arguments: Value, breakpoints: Vec<(String, u32, Option<String>)>) -> StartSpec {
    StartSpec { id: id.into(), adapter: adapter.into(), children, program: program.into(), cwd: "/w".into(), request: "launch", request_arguments, breakpoints, approver: None }
}

fn breakpoints_arg() -> Vec<(String, u32, Option<String>)> {
    vec![("/w/app.py".to_string(), 3, None)]
}

fn breakpoints_files(b: &[(String, u32, Option<String>)]) -> std::collections::BTreeSet<String> {
    b.iter().map(|(p, _, _)| p.clone()).collect()
}

fn full_caps() -> Value {
    json!({ "supportsConfigurationDoneRequest": true, "supportsFunctionBreakpoints": true, "supportsSetVariable": true, "supportsTerminateRequest": true,
            "exceptionBreakpointFilters": [{ "filter": "raised", "label": "Raised" }, { "filter": "uncaught", "label": "Uncaught" }] })
}

#[tokio::test]
async fn a_launch_sets_its_breakpoints_before_configuration_is_done_and_stops_at_the_start() {
    let (session, _adapter, seen) = started(full_caps(), breakpoints_arg()).await;
    assert_eq!(seen, vec!["initialize", "launch", "setBreakpoints", "configurationDone", "stackTrace"], "the order DAP asks for: breakpoints before configurationDone");
    assert_eq!(session.status(), Status::Stopped);
    let stop = session.current_stop().unwrap();
    assert_eq!((stop.reason.as_str(), stop.thread_id), ("entry", 1));
    assert_eq!(stop.frame.unwrap().name, "main", "it is told where it stopped");
    let bps = session.breakpoints();
    assert_eq!(bps[0].0, "/w/app.py");
    assert!(bps[0].1[0].verified && bps[0].1[0].id == Some(10));
}

#[tokio::test]
async fn continuing_waits_for_the_next_stop_and_says_where() {
    let (session, mut adapter, _) = started(full_caps(), breakpoints_arg()).await;
    let s = session.clone();
    let run = tokio::spawn(async move { s.resume("continue", Duration::from_secs(5)).await });
    let req = adapter.expect("continue").await;
    assert_eq!(req["arguments"]["threadId"], 1);
    adapter.respond(&req, json!({ "allThreadsContinued": true })).await;
    adapter.event("stopped", json!({ "reason": "breakpoint", "threadId": 1, "hitBreakpointIds": [10] })).await;
    let trace = adapter.expect("stackTrace").await;
    adapter.respond(&trace, json!({ "stackFrames": [{ "id": 101, "name": "work", "source": { "path": "/w/app.py" }, "line": 3, "column": 5 }] })).await;
    match run.await.unwrap().unwrap() {
        Outcome::Stopped(stop) => {
            assert_eq!(stop.reason, "breakpoint");
            let f = stop.frame.unwrap();
            assert_eq!((f.name.as_str(), f.line, f.id), ("work", 3, 101));
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_wait_that_runs_out_says_the_program_is_still_running_and_a_later_stop_is_not_lost() {
    let (session, mut adapter, _) = started(full_caps(), breakpoints_arg()).await;
    let s = session.clone();
    let run = tokio::spawn(async move { s.resume("continue", Duration::from_millis(200)).await });
    let req = adapter.expect("continue").await;
    adapter.respond(&req, json!({})).await;
    assert_eq!(run.await.unwrap().unwrap(), Outcome::StillRunning, "not an error");
    assert_eq!(session.status(), Status::Running);

    // The stop comes after the wait ended.
    adapter.event("stopped", json!({ "reason": "breakpoint", "threadId": 1 })).await;
    for _ in 0..100 {
        if session.status() == Status::Stopped {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(session.status(), Status::Stopped);
    let s = session.clone();
    let call = tokio::spawn(async move { s.stack_trace(None).await });
    let trace = adapter.expect("stackTrace").await;
    assert_eq!(trace["arguments"]["levels"], 20, "a default that does not flood the context");
    adapter.respond(&trace, json!({ "stackFrames": [{ "id": 1, "name": "f", "line": 7 }] })).await;
    assert_eq!(call.await.unwrap().unwrap()[0].line, 7);
}

#[tokio::test]
async fn the_program_ending_is_reported_with_its_exit_code_and_its_output_is_kept() {
    let (session, mut adapter, _) = started(full_caps(), breakpoints_arg()).await;
    let s = session.clone();
    let run = tokio::spawn(async move { s.resume("continue", Duration::from_secs(5)).await });
    let req = adapter.expect("continue").await;
    adapter.respond(&req, json!({})).await;
    adapter.event("output", json!({ "category": "stdout", "output": "hello\n" })).await;
    adapter.event("output", json!({ "category": "stderr", "output": "oops\n" })).await;
    adapter.event("output", json!({ "category": "telemetry", "output": "secret-metrics" })).await;
    adapter.event("exited", json!({ "exitCode": 2 })).await;
    adapter.event("terminated", json!({})).await;
    assert_eq!(run.await.unwrap().unwrap(), Outcome::Exited { code: Some(2) });
    let out = session.output();
    assert!(out.contains("hello") && out.contains("[stderr] oops") && !out.contains("secret-metrics"), "{out}");
    assert!(session.resume("continue", Duration::from_secs(1)).await.unwrap_err().contains("has ended"));
}

#[tokio::test]
async fn breakpoints_resend_the_whole_file_and_a_late_verdict_is_applied() {
    let (session, mut adapter, _) = started(full_caps(), breakpoints_arg()).await;
    let s = session.clone();
    let add = tokio::spawn(async move { s.set_breakpoint("/w/app.py", 8, Some("x > 1".into())).await });
    let set = adapter.expect("setBreakpoints").await;
    let lines: Vec<u64> = set["arguments"]["breakpoints"].as_array().unwrap().iter().map(|b| b["line"].as_u64().unwrap()).collect();
    assert_eq!(lines, vec![3, 8], "the file's whole list, not just the new one");
    assert_eq!(set["arguments"]["breakpoints"][1]["condition"], "x > 1");
    adapter.respond(&set, json!({ "breakpoints": [{ "id": 10, "verified": true, "line": 3 }, { "id": 11, "verified": false, "message": "not loaded yet" }] })).await;
    let after = add.await.unwrap().unwrap();
    assert!(after[0].verified && !after[1].verified);
    assert_eq!(after[1].message.as_deref(), Some("not loaded yet"));

    // The adapter verifies it later, and moves it.
    adapter.event("breakpoint", json!({ "reason": "changed", "breakpoint": { "id": 11, "verified": true, "line": 9 } })).await;
    for _ in 0..100 {
        if session.breakpoints()[0].1[1].verified {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let bp = session.breakpoints()[0].1[1].clone();
    assert!(bp.verified && bp.actual_line == Some(9) && bp.line == 8, "{bp:?}");

    let s = session.clone();
    let remove = tokio::spawn(async move { s.remove_breakpoint("/w/app.py", 3).await });
    let set = adapter.expect("setBreakpoints").await;
    assert_eq!(set["arguments"]["breakpoints"].as_array().unwrap().len(), 1);
    adapter.respond(&set, json!({ "breakpoints": [{ "id": 11, "verified": true }] })).await;
    assert_eq!(remove.await.unwrap().unwrap().len(), 1);
    assert!(session.remove_breakpoint("/w/app.py", 99).await.unwrap_err().contains("no breakpoint is set at"));
}

#[tokio::test]
async fn looking_at_the_program_reads_frames_scopes_variables_and_evaluates() {
    let (session, mut adapter, _) = started(full_caps(), breakpoints_arg()).await;
    let s = session.clone();
    let scopes = tokio::spawn(async move { s.scopes(None).await });
    let req = adapter.expect("scopes").await;
    assert_eq!(req["arguments"]["frameId"], 100, "the top frame of the stop");
    adapter.respond(&req, json!({ "scopes": [{ "name": "Locals", "variablesReference": 5, "expensive": false }, { "name": "Globals", "variablesReference": 6, "expensive": true }] })).await;
    let scopes = scopes.await.unwrap().unwrap();
    assert_eq!((scopes[0].name.as_str(), scopes[0].reference, scopes[1].expensive), ("Locals", 5, true));

    let s = session.clone();
    let vars = tokio::spawn(async move { s.variables(5, Some(10), Some(100_000)).await });
    let req = adapter.expect("variables").await;
    assert_eq!(req["arguments"]["count"], MAX_VARIABLES, "never more than the cap, whatever is asked");
    assert_eq!(req["arguments"]["start"], 10);
    adapter.respond(&req, json!({ "variables": [{ "name": "x", "value": "42", "type": "int", "variablesReference": 0 }, { "name": "d", "value": "{...}", "variablesReference": 9 }] })).await;
    let vars = vars.await.unwrap().unwrap();
    assert_eq!((vars[0].name.as_str(), vars[0].value.as_str(), vars[0].kind.as_deref()), ("x", "42", Some("int")));
    assert_eq!(vars[1].reference, 9);

    let s = session.clone();
    let eval = tokio::spawn(async move { s.evaluate("x + 1", None, "repl").await });
    let req = adapter.expect("evaluate").await;
    assert_eq!((req["arguments"]["expression"].clone(), req["arguments"]["frameId"].clone(), req["arguments"]["context"].clone()), (json!("x + 1"), json!(100), json!("repl")));
    adapter.respond(&req, json!({ "result": "43", "type": "int", "variablesReference": 0 })).await;
    assert_eq!(eval.await.unwrap().unwrap().result, "43");
}

#[tokio::test]
async fn with_no_stop_there_is_no_stack_and_no_frame_to_guess() {
    let (session, mut adapter, _) = started(full_caps(), breakpoints_arg()).await;
    let s = session.clone();
    let run = tokio::spawn(async move { s.resume("continue", Duration::from_millis(100)).await });
    let req = adapter.expect("continue").await;
    adapter.respond(&req, json!({})).await;
    assert_eq!(run.await.unwrap().unwrap(), Outcome::StillRunning);
    assert!(session.stack_trace(None).await.unwrap_err().contains("not stopped"));
    assert!(session.scopes(None).await.unwrap_err().contains("no frame to use"));
}

#[tokio::test]
async fn a_pause_that_gets_no_stop_does_not_claim_the_program_paused() {
    let (session, mut adapter, _) = started(full_caps(), breakpoints_arg()).await;
    let s = session.clone();
    let run = tokio::spawn(async move { s.resume("continue", Duration::from_millis(50)).await });
    let req = adapter.expect("continue").await;
    adapter.respond(&req, json!({})).await;
    run.await.unwrap().unwrap();
    let s = session.clone();
    let pause = tokio::spawn(async move { s.pause(Duration::from_millis(200)).await });
    // Threads are asked for: the stop that would have named one is gone.
    let threads = adapter.expect("threads").await;
    adapter.respond(&threads, json!({ "threads": [{ "id": 1, "name": "main" }] })).await;
    let req = adapter.expect("pause").await;
    adapter.respond(&req, json!({})).await;
    assert_eq!(pause.await.unwrap().unwrap(), Outcome::StillRunning, "no stop arrived, so it is not reported as stopped");
}

#[tokio::test]
async fn an_adapter_that_dies_ends_the_session_with_what_it_said() {
    let (session, adapter, _) = started(full_caps(), breakpoints_arg()).await;
    drop(adapter);
    for _ in 0..100 {
        if session.status() == Status::Terminated {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(session.status(), Status::Terminated);
    assert!(session.end_note().unwrap().contains("exited"));
    assert!(session.evaluate("1", None, "repl").await.unwrap_err().contains("has ended"));
}

#[tokio::test]
async fn a_launch_the_adapter_refuses_fails_with_its_reason_and_ends_the_adapter() {
    let (client, events, mut adapter) = scripted();
    let script = tokio::spawn(async move {
        let init = adapter.expect("initialize").await;
        adapter.respond(&init, json!({ "supportsConfigurationDoneRequest": true })).await;
        let launch = adapter.expect("launch").await;
        adapter.event("initialized", json!({})).await;
        let done = adapter.expect("configurationDone").await;
        adapter.respond(&done, Value::Null).await;
        adapter.fail(&launch, "program '/w/nope.py' does not exist").await;
        adapter
    });
    let c = client.clone();
    let e = Session::start(spec("d", "mock", false, "/w/nope.py", json!({}), vec![]), client, events).await.err().expect("a failure");
    assert!(e.contains("does not exist") && e.contains("mock debug adapter"), "{e}");
    assert!(c.is_closed(), "the adapter is ended, not left running");
    let _ = script.await;
}

#[tokio::test]
async fn a_missing_python_module_says_how_to_install_it() {
    assert!(explain_failure("debugpy", "the debug adapter exited", "/usr/bin/python: No module named debugpy").contains("pip install debugpy"));
    assert!(explain_failure("gdb", "boom", "").contains("gdb debug adapter couldn't start the program: boom"));
}

#[tokio::test]
async fn exceptions_function_breakpoints_and_variables_use_what_the_adapter_offers() {
    let (session, mut adapter, _) = started(full_caps(), breakpoints_arg()).await;
    assert_eq!(session.exception_filters().len(), 2);
    assert!(session.set_exception_breakpoints(vec!["nope".into()]).await.unwrap_err().contains("not one of this adapter's exception filters"));
    let s = session.clone();
    let call = tokio::spawn(async move { s.set_exception_breakpoints(vec!["uncaught".into()]).await });
    let req = adapter.expect("setExceptionBreakpoints").await;
    assert_eq!(req["arguments"]["filters"], json!(["uncaught"]));
    adapter.respond(&req, json!({})).await;
    call.await.unwrap().unwrap();

    let s = session.clone();
    let call = tokio::spawn(async move { s.set_function_breakpoint("compute", None).await });
    let req = adapter.expect("setFunctionBreakpoints").await;
    adapter.respond(&req, json!({ "breakpoints": [{ "id": 20, "verified": true }] })).await;
    assert!(call.await.unwrap().unwrap()[0].verified);

    let s = session.clone();
    let call = tokio::spawn(async move { s.set_variable(5, "x", "7").await });
    let req = adapter.expect("setVariable").await;
    adapter.respond(&req, json!({ "value": "7" })).await;
    assert_eq!(call.await.unwrap().unwrap(), "7");
}

#[tokio::test]
async fn terminating_asks_the_adapter_to_stop_the_program_then_ends_it() {
    let (session, mut adapter, _) = started(full_caps(), breakpoints_arg()).await;
    let s = session.clone();
    let call = tokio::spawn(async move { s.terminate().await });
    let t = adapter.expect("terminate").await;
    adapter.respond(&t, Value::Null).await;
    let d = adapter.expect("disconnect").await;
    assert_eq!(d["arguments"]["terminateDebuggee"], true, "the program goes with the session");
    adapter.respond(&d, Value::Null).await;
    call.await.unwrap();
    assert_eq!(session.status(), Status::Terminated);
    assert!(!session.is_live());
}

#[test]
fn the_output_buffer_keeps_the_end_and_says_it_dropped_the_start() {
    let mut out = Output::default();
    out.push("start\n");
    assert_eq!(out.text(), "start\n");
    for _ in 0..20 {
        out.push(&"x".repeat(10_000));
    }
    let text = out.text();
    assert!(text.starts_with("[earlier output dropped]"), "{}", &text[..40]);
    assert!(text.len() <= OUTPUT_CAP + 40 && !text.contains("start"));
    let mut one = Output::default();
    one.push(&format!("{}END", "y".repeat(OUTPUT_CAP * 2)));
    assert!(one.text().ends_with("END") && one.text().len() <= OUTPUT_CAP + 40, "one huge chunk keeps its end");
}

// ── a child session, over TCP the way js-debug does it ──

async fn put(w: &mut tokio::net::tcp::OwnedWriteHalf, v: Value) {
    use tokio::io::AsyncWriteExt;
    let body = v.to_string();
    w.write_all(format!("Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
}

async fn take(r: &mut tokio::io::BufReader<tokio::net::tcp::OwnedReadHalf>, command: &str) -> Value {
    loop {
        match tokio::time::timeout(Duration::from_secs(5), crate::lsp::client::read_frame(r)).await.expect("the client sent nothing") {
            crate::lsp::client::Frame::Message(m) if m["type"] == "request" && m["command"] == command => return m,
            crate::lsp::client::Frame::Message(_) => continue,
            _ => panic!("the connection ended while waiting for {command}"),
        }
    }
}

fn reply(req: &Value, body: Value) -> Value {
    json!({ "seq": 0, "type": "response", "request_seq": req["seq"], "success": true, "command": req["command"], "body": body })
}

#[tokio::test]
async fn a_start_debugging_request_opens_a_child_session_that_takes_over() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        // The root connection: the usual handshake, then the adapter asks for a second session.
        let (sock, _) = listener.accept().await.unwrap();
        let (r, mut w) = sock.into_split();
        let mut r = tokio::io::BufReader::new(r);
        let init = take(&mut r, "initialize").await;
        assert_eq!(init["arguments"]["supportsStartDebuggingRequest"], true, "a child session is offered only to adapters that make them");
        put(&mut w, reply(&init, json!({ "supportsConfigurationDoneRequest": true }))).await;
        let launch = take(&mut r, "launch").await;
        put(&mut w, json!({ "seq": 0, "type": "event", "event": "initialized" })).await;
        let set = take(&mut r, "setBreakpoints").await;
        put(&mut w, reply(&set, json!({ "breakpoints": [{ "id": 1, "verified": true, "line": 3 }] }))).await;
        let done = take(&mut r, "configurationDone").await;
        put(&mut w, reply(&done, Value::Null)).await;
        put(&mut w, reply(&launch, Value::Null)).await;
        put(&mut w, json!({ "seq": 77, "type": "request", "command": "startDebugging", "arguments": { "request": "launch", "configuration": { "type": "pwa-node", "program": "/w/app.js" } } })).await;

        // The child connection.
        let (sock2, _) = listener.accept().await.unwrap();
        let (r2, mut w2) = sock2.into_split();
        let mut r2 = tokio::io::BufReader::new(r2);
        let init2 = take(&mut r2, "initialize").await;
        put(&mut w2, reply(&init2, json!({ "supportsConfigurationDoneRequest": true }))).await;
        let launch2 = take(&mut r2, "launch").await;
        assert_eq!(launch2["arguments"]["program"], "/w/app.js", "the configuration the adapter chose");
        assert_eq!(launch2["arguments"]["cwd"], "/w", "in the session's directory unless it said otherwise");
        put(&mut w2, json!({ "seq": 0, "type": "event", "event": "initialized" })).await;
        let set2 = take(&mut r2, "setBreakpoints").await;
        assert_eq!(set2["arguments"]["breakpoints"][0]["line"], 3, "the child gets the breakpoints too");
        put(&mut w2, reply(&set2, json!({ "breakpoints": [{ "id": 2, "verified": true, "line": 3 }] }))).await;
        let done2 = take(&mut r2, "configurationDone").await;
        put(&mut w2, reply(&done2, Value::Null)).await;
        put(&mut w2, reply(&launch2, Value::Null)).await;
        put(&mut w2, json!({ "seq": 0, "type": "event", "event": "stopped", "body": { "reason": "breakpoint", "threadId": 5 } })).await;
        let trace = take(&mut r2, "stackTrace").await;
        put(&mut w2, reply(&trace, json!({ "stackFrames": [{ "id": 9, "name": "run", "source": { "path": "/w/app.js" }, "line": 3, "column": 1 }], "totalFrames": 1 }))).await;
        // The root is told the second session is up.
        let answered = loop {
            match crate::lsp::client::read_frame(&mut r).await {
                crate::lsp::client::Frame::Message(m) if m["type"] == "response" && m["request_seq"] == 77 => break m,
                crate::lsp::client::Frame::Message(_) => continue,
                _ => panic!("the root ended before it was answered"),
            }
        };
        assert_eq!(answered["success"], true);
        // Run control goes to the child, not the root.
        let resumed = take(&mut r2, "continue").await;
        put(&mut w2, reply(&resumed, json!({}))).await;
        (r, w, r2, w2)
    });
    let (client, events) = DapClient::connect(port).await.unwrap();
    let session = Session::start(spec("debug-js", "js-debug", true, "/w/app.js", json!({ "program": "/w/app.js" }), breakpoints_arg()), client, events).await.expect("a session");
    assert_eq!(session.status(), Status::Stopped, "the child's stop is the session's");
    assert_eq!(session.current_stop().map(|s| (s.reason, s.thread_id)), Some(("breakpoint".to_string(), 5)));
    session.resume("continue", Duration::from_millis(300)).await.expect("the continue reached the child");
    let _keep_open = server.await.unwrap();
    session.terminate().await;
}

// ── the rest of what a serious debugger needs ──

#[path = "session_more_tests.rs"]
mod more;
