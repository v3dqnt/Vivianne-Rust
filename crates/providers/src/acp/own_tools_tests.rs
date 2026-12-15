//! Tests for `own_tools.rs`.

use super::*;

fn tool(name: &str) -> OfferedTool {
    OfferedTool {
        name: name.into(),
        summary: format!("does {name}"),
        description: format!("Does {name}."),
        schema: json!({ "type": "object", "properties": {} }),
    }
}

fn bridge() -> Arc<Bridge> {
    let bridge = Bridge::new();
    bridge.offer(vec![tool("recall"), tool("remember")]);
    bridge
}

fn echo() -> CallFn {
    Arc::new(|name, args| {
        Box::pin(async move { ToolOutput::text(format!("{name}:{args}"), false) })
    })
}

#[tokio::test]
async fn it_introduces_itself_and_lists_only_what_is_offered() {
    let bridge = bridge();
    let hello = bridge
        .request("initialize", &json!({ "protocolVersion": "2025-06-18" }))
        .await
        .expect("answers");
    assert_eq!(
        hello["protocolVersion"], "2025-06-18",
        "the version the client asked for is the one answered"
    );
    assert_eq!(hello["serverInfo"]["name"], "vivianne");
    assert_eq!(
        bridge.request("ping", &Value::Null).await.expect("answers"),
        json!({})
    );
    let listed = bridge
        .request("tools/list", &Value::Null)
        .await
        .expect("answers");
    let names: Vec<&str> = listed["tools"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(names, ["recall", "remember"]);
    assert_eq!(listed["tools"][0]["inputSchema"]["type"], "object");
    assert_eq!(
        bridge
            .request("resources/list", &Value::Null)
            .await
            .expect_err("not a method")
            .0,
        -32601
    );
}

#[tokio::test]
async fn a_call_runs_only_for_an_offered_tool_and_only_while_a_turn_is_running() {
    let bridge = bridge();
    let call = |name: &str| json!({ "name": name, "arguments": { "q": 1 } });
    // Nobody is watching: refused, as a tool error the agent can read.
    let idle = bridge
        .request("tools/call", &call("recall"))
        .await
        .expect("answers");
    assert_eq!(idle["isError"], true);
    assert!(
        idle["content"][0]["text"]
            .as_str()
            .is_some_and(|t| t.contains("no turn running"))
    );

    bridge.begin(echo());
    let ran = bridge
        .request("tools/call", &call("recall"))
        .await
        .expect("answers");
    assert_eq!(
        (ran["isError"].clone(), ran["content"][0]["text"].clone()),
        (json!(false), json!("recall:{\"q\":1}"))
    );
    // A tool that is not on the list is not run, however it is asked for.
    for name in ["vault", "shell", "write", "nope"] {
        assert_eq!(
            bridge
                .request("tools/call", &call(name))
                .await
                .expect_err("refused")
                .0,
            -32602,
            "{name}"
        );
    }
    bridge.end();
    assert_eq!(
        bridge
            .request("tools/call", &call("recall"))
            .await
            .expect("answers")["isError"],
        true,
        "the turn is over"
    );
}

#[test]
fn the_agent_is_told_what_it_has_and_only_when_that_changed() {
    assert_eq!(instructions(false, &[]), None, "nothing to say");
    let tools = [tool("recall")];
    let text = instructions(false, &tools).expect("something to say");
    assert!(text.contains("recall: does recall") && text.contains("Plan mode is off"));
    let plan = instructions(true, &[]).expect("something to say");
    assert!(plan.contains("Plan mode is on") && !plan.contains("recall"));

    // The first turn says it; the same state again says nothing.
    let (send, last) = next_instructions(&None, true, &[]);
    assert!(send.is_some());
    assert_eq!(next_instructions(&last, true, &[]).0, None);
    // Plan mode going off with nothing else to say still tells it.
    let (send, last) = next_instructions(&last, false, &[]);
    assert!(send.is_some_and(|s| s.contains("Plan mode is off")));
    assert_eq!(last, None);
    assert_eq!(
        next_instructions(&last, false, &[]).0,
        None,
        "and then it is quiet"
    );
    // With tools, the text carries the plan line itself and is sent whole when it changes.
    let (_, last) = next_instructions(&None, false, &tools);
    let (send, _) = next_instructions(&last, true, &tools);
    assert!(send.is_some_and(|s| s.contains("Plan mode is on")));
}

/// One raw HTTP exchange with the endpoint.
async fn exchange(port: u16, request: &str) -> String {
    let mut sock = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connects");
    sock.write_all(request.as_bytes()).await.expect("writes");
    let mut out = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), sock.read_to_end(&mut out))
        .await
        .expect("an answer")
        .expect("reads");
    String::from_utf8_lossy(&out).into_owned()
}

fn post(token: Option<&str>, host: &str, body: &str) -> String {
    let auth = token
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    format!(
        "POST /mcp HTTP/1.1\r\nHost: {host}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

#[tokio::test]
async fn the_http_endpoint_wants_the_token_and_a_loopback_host_and_answers_json_rpc() {
    let bridge = bridge();
    bridge.begin(echo());
    let http = serve(bridge).await.expect("a port");
    let port: u16 = http
        .url
        .rsplit(':')
        .next()
        .expect("a port")
        .trim_end_matches("/mcp")
        .parse()
        .expect("a number");
    let host = format!("127.0.0.1:{port}");
    let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;

    assert!(
        exchange(port, &post(None, &host, list))
            .await
            .starts_with("HTTP/1.1 401")
    );
    assert!(
        exchange(port, &post(Some("not-it"), &host, list))
            .await
            .starts_with("HTTP/1.1 401")
    );
    let rebinding = exchange(port, &post(Some(&http.token), "evil.example:80", list)).await;
    assert!(
        rebinding.starts_with("HTTP/1.1 403"),
        "a page in the user's browser can't reach it by name: {rebinding}"
    );

    let ok = exchange(port, &post(Some(&http.token), &host, list)).await;
    assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
    let body: Value =
        serde_json::from_str(ok.split("\r\n\r\n").nth(1).unwrap_or_default()).expect("json");
    assert_eq!(
        (body["jsonrpc"].clone(), body["id"].clone()),
        (json!("2.0"), json!(1))
    );
    assert!(
        body["result"]["tools"]
            .as_array()
            .is_some_and(|t| t.iter().any(|t| t["name"] == "recall"))
    );

    let called = exchange(port, &post(Some(&http.token), &host, r#"{"jsonrpc":"2.0","id":"c","method":"tools/call","params":{"name":"recall","arguments":{"q":"x"}}}"#)).await;
    assert!(called.contains("recall:{\\\"q\\\":\\\"x\\\"}"), "{called}");
    let refused = exchange(port, &post(Some(&http.token), &host, r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"vault","arguments":{}}}"#)).await;
    assert!(refused.contains("-32602"), "{refused}");

    let note = exchange(
        port,
        &post(
            Some(&http.token),
            &host,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        ),
    )
    .await;
    assert!(
        note.starts_with("HTTP/1.1 202"),
        "a notification is accepted, not answered: {note}"
    );
    assert!(
        exchange(port, &post(Some(&http.token), &host, "[]"))
            .await
            .starts_with("HTTP/1.1 400")
    );
    let junk = exchange(port, &post(Some(&http.token), &host, "not json")).await;
    assert!(
        junk.starts_with("HTTP/1.1 400") && junk.contains("-32700"),
        "{junk}"
    );
    let get = exchange(
        port,
        &format!(
            "GET /mcp HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {}\r\n\r\n",
            http.token
        ),
    )
    .await;
    assert!(get.starts_with("HTTP/1.1 405"), "{get}");
    let elsewhere = exchange(port, &format!("POST /other HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {}\r\nContent-Length: 0\r\n\r\n", http.token)).await;
    assert!(elsewhere.starts_with("HTTP/1.1 404"), "{elsewhere}");
    let chunked = exchange(
        port,
        &format!("POST /mcp HTTP/1.1\r\nHost: {host}\r\nTransfer-Encoding: chunked\r\n\r\n"),
    )
    .await;
    assert!(chunked.starts_with("HTTP/1.1 501"), "{chunked}");

    // Closing it closes the port.
    drop(http);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_err(),
        "nothing listens once it is dropped"
    );
}

#[test]
fn the_users_servers_go_to_the_agent_in_the_shape_its_version_takes_and_only_over_what_it_takes() {
    let specs = [
        McpServerSpec::Stdio {
            name: "mem".into(),
            command: "no-such-program-here".into(),
            args: vec!["-y".into()],
            env: vec![("K".into(), "V".into())],
        },
        McpServerSpec::Http {
            name: "web".into(),
            url: "https://x.test/mcp".into(),
            headers: vec![("A".into(), "B".into())],
        },
    ];
    let v1 = servers_json(&specs, false, true, true);
    assert_eq!(v1.len(), 2);
    assert!(
        v1[0].get("type").is_none() && v1[0]["env"][0]["name"] == "K",
        "{}",
        v1[0]
    );
    assert_eq!(v1[1]["type"], "http");
    let v2 = servers_json(&specs, true, true, false);
    assert_eq!(
        (v2.len(), v2[0]["type"].clone()),
        (1, json!("stdio")),
        "no http: only the program"
    );
    assert!(servers_json(&specs, true, false, false).is_empty());
}

/// An agent that reaches MCP over its own connection (`mcp/connect`, `mcp/message`) is answered there, with the
/// same rules as over HTTP.
#[tokio::test]
async fn an_agent_can_reach_the_tools_over_its_own_connection() {
    let (conn, mut agent) = super::super::conn::testing::peer("a");
    conn.mcp.offer(vec![tool("recall")]);
    conn.mcp.begin(echo());
    let ask = |id: u64, method: &str, params: Value| {
        let conn = conn.clone();
        let method = method.to_owned();
        tokio::spawn(async move { conn.answer_mcp(json!(id), method, params).await });
    };
    ask(1, "mcp/connect", json!({ "serverId": "vivianne" }));
    let connected = agent.recv().await;
    assert!(
        connected["result"]["connectionId"]
            .as_str()
            .is_some_and(|c| c.starts_with("vivianne-")),
        "{connected}"
    );
    ask(2, "mcp/connect", json!({ "serverId": "someone-else" }));
    assert_eq!(agent.recv().await["error"]["code"], -32602);
    ask(3, "mcp/message", json!({ "method": "tools/list" }));
    assert_eq!(agent.recv().await["result"]["tools"][0]["name"], "recall");
    ask(
        4,
        "mcp/message",
        json!({ "method": "tools/call", "params": { "name": "recall", "arguments": { "q": 1 } } }),
    );
    assert_eq!(
        agent.recv().await["result"]["content"][0]["text"],
        "recall:{\"q\":1}"
    );
    ask(
        5,
        "mcp/message",
        json!({ "method": "tools/call", "params": { "name": "shell", "arguments": {} } }),
    );
    assert_eq!(
        agent.recv().await["error"]["code"],
        -32602,
        "a tool that is not offered is not run"
    );
}

#[tokio::test]
async fn the_tools_go_over_http_to_an_agent_that_takes_both_ways() {
    use super::super::conn::testing::{greeted, peer};
    let offered = |ways: Value| async move {
        let (conn, _agent) = peer("a");
        greeted(
            &conn,
            2,
            json!({ "capabilities": { "session": { "mcp": ways } } }),
        );
        conn.own_mcp_server().await.map(|s| s["type"].clone())
    };
    assert_eq!(
        offered(json!({ "http": {}, "acp": {} })).await,
        Some(json!("http"))
    );
    assert_eq!(offered(json!({ "acp": {} })).await, Some(json!("acp")));
    assert_eq!(offered(json!({ "stdio": {} })).await, None);
}

#[tokio::test]
async fn a_notification_sent_as_a_request_is_acknowledged() {
    let bridge = bridge();
    assert_eq!(
        bridge
            .request("notifications/initialized", &Value::Null)
            .await
            .expect("answers"),
        json!({})
    );
}

#[test]
fn a_secret_is_compared_whole() {
    assert!(same(b"abc", b"abc"));
    assert!(!same(b"abc", b"abd") && !same(b"abc", b"ab") && !same(b"", b"a"));
}
