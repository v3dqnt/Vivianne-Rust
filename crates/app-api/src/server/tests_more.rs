//! Models, memory and app tools, end to end, with a fake runner and a temporary home.

use std::sync::Mutex;

use super::tests::{open, rpc, temp_home};
use super::*;
use crate::wire::{self, Complete, Completion};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

#[derive(Default)]
struct Fake {
    notes: Mutex<Vec<String>>,
}

impl Runner for Fake {
    fn start(
        &self,
        _: RunSpec,
        _: mpsc::UnboundedSender<SessionEvent>,
        _: CancellationToken,
    ) -> Result<(), String> {
        Err("no sessions here".into())
    }
    fn complete(
        &self,
        req: Complete,
        deltas: mpsc::UnboundedSender<String>,
        _: CancellationToken,
    ) -> Later<Completion> {
        let _ = deltas.send("h".into());
        let _ = deltas.send("i".into());
        let max = req.max_tokens;
        Box::pin(async move {
            assert!(max.is_some_and(|m| m <= 20));
            Ok(Completion {
                text: "hi".into(),
                input_tokens: 10,
                output_tokens: 5,
                cut: false,
            })
        })
    }
    fn remember(&self, _: PathBuf, app: String, text: String) -> Later<()> {
        self.notes.lock().unwrap().push(format!("[{app}] {text}"));
        Box::pin(async { Ok(()) })
    }
    fn recall(&self, _: PathBuf, _: String, _: usize) -> Later<Vec<String>> {
        let found = self.notes.lock().unwrap().clone();
        Box::pin(async move { Ok(found) })
    }
}

fn hello(token: Option<&str>) -> Value {
    json!({ "api_version": crate::API_VERSION, "token": token,
        "manifest": { "id": "kit", "name": "Kit", "version": "1", "capabilities": ["model_routing", "memory", "tools"] } })
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, start to end.
async fn an_app_uses_models_memory_and_offers_tools_the_agent_calls_through_mcp() {
    let home = temp_home("more");
    let project = home.join("project");
    let other = home.join("other");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let bound = bind(&home, Arc::new(Fake::default()), 0).await.unwrap();
    let addr = bound.addr();
    let stop = CancellationToken::new();
    tokio::spawn(bound.run(stop.clone()));

    let mut ws = open(addr).await;
    let token = rpc(&mut ws, 1, "hello", hello(None)).await["result"]["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let folder = crate::grants::plain_path(std::fs::canonicalize(&project).unwrap())
        .display()
        .to_string();
    // Approval alone leaves the model out: it spends the person's keys.
    Grants::update(&home, |g| {
        g.approve(
            "kit",
            &[],
            std::slice::from_ref(&folder),
            Some(&crate::grants::code_of(g, "kit")),
        )
        .map(|()| ((), true))
    })
    .unwrap();
    let mut ws = open(addr).await;
    rpc(&mut ws, 1, "hello", hello(Some(&token))).await;
    let ask =
        json!({ "provider": "p", "model": "m", "messages": [{ "role": "user", "text": "yo" }] });
    assert_eq!(
        rpc(&mut ws, 2, "model.complete", ask.clone()).await["error"]["code"],
        wire::code::FORBIDDEN
    );

    Grants::update(&home, |g| {
        g.approve(
            "kit",
            &[crate::Capability::ModelRouting],
            std::slice::from_ref(&folder),
            Some(&crate::grants::code_of(g, "kit")),
        )?;
        g.set_daily_tokens("kit", 20)?;
        Ok(((), true))
    })
    .unwrap();
    // Text arrives in pieces, then the answer; 15 tokens of 20 are spent each time, then the allowance stops it.
    ws.send(Message::text(
        json!({ "jsonrpc": "2.0", "id": 3, "method": "model.complete", "params": ask }).to_string(),
    ))
    .await
    .unwrap();
    let mut pieces = String::new();
    loop {
        let Some(Ok(Message::Text(t))) = ws.next().await else {
            panic!("closed")
        };
        let v: Value = serde_json::from_str(&t).unwrap();
        if v["method"] == "model.delta" {
            pieces.push_str(v["params"]["text"].as_str().unwrap());
        } else if v["id"] == 3 {
            assert_eq!(v["result"]["text"], "hi");
            break;
        }
    }
    assert_eq!(pieces, "hi");
    assert!(rpc(&mut ws, 4, "model.complete", ask.clone()).await["result"].is_object());
    assert_eq!(
        rpc(&mut ws, 5, "model.complete", ask).await["error"]["code"],
        wire::code::LIMIT
    );

    // Memory: only in the app's folders.
    let note = |w: &std::path::Path| json!({ "workspace": w.display().to_string(), "text": "the build uses bun" });
    assert_eq!(
        rpc(&mut ws, 6, "memory.write", note(&other)).await["error"]["code"],
        wire::code::WORKSPACE
    );
    assert!(rpc(&mut ws, 7, "memory.write", note(&project)).await["result"].is_object());
    let found = rpc(
        &mut ws,
        8,
        "memory.search",
        json!({ "workspace": folder, "query": "build" }),
    )
    .await;
    assert_eq!(found["result"]["memories"][0], "[kit] the build uses bun");

    // Tools: bad names are refused; good ones reach the agent through the MCP bridge.
    let bad = rpc(
        &mut ws,
        9,
        "tools.register",
        json!({ "tools": [{ "name": "a__b" }] }),
    )
    .await;
    assert_eq!(bad["error"]["code"], wire::code::PARAMS);
    let ok = rpc(
        &mut ws,
        10,
        "tools.register",
        json!({ "tools": [{ "name": "add", "description": "Adds a card" }] }),
    )
    .await;
    assert_eq!(ok["result"]["registered"], 1);
    tokio::spawn(async move {
        while let Some(Ok(Message::Text(t))) = ws.next().await {
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["method"] == "tool.call" {
                let reply = json!({ "jsonrpc": "2.0", "id": v["id"], "result": { "text": format!("added {}", v["params"]["arguments"]["title"]) } });
                ws.send(Message::text(reply.to_string())).await.unwrap();
            }
        }
    });

    let url = format!("ws://{addr}");
    assert!(
        crate::mcp::bridge(
            tokio::io::BufReader::new(&b""[..]),
            Vec::new(),
            &url,
            "wrong",
            None
        )
        .await
        .is_err()
    );
    let host = std::fs::read_to_string(host_token_path(&home)).unwrap();
    let input = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "kit__add", "arguments": { "title": "x" } } }),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "kit__nope", "arguments": {} } }),
    ]
    .iter()
    .fold(String::new(), |mut all, v| {
        all.push_str(&v.to_string());
        all.push('\n');
        all
    });
    let mut output = Vec::new();
    crate::mcp::bridge(
        tokio::io::BufReader::new(input.as_bytes()),
        &mut output,
        &url,
        host.trim(),
        Some(folder.clone()),
    )
    .await
    .unwrap();
    let mut replies: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), 4);
    // Each request is answered on its own, so in any order.
    replies.sort_by_key(|r| r["id"].as_u64());
    assert_eq!(replies[1]["result"]["tools"][0]["name"], "kit__add");
    assert!(
        replies[1]["result"]["tools"][0]["description"]
            .as_str()
            .unwrap()
            .starts_with("From the micro-app Kit")
    );
    assert_eq!(replies[2]["result"]["content"][0]["text"], "added \"x\"");
    assert_eq!(replies[3]["result"]["isError"], true);

    // Switched off: its tools are gone.
    Grants::update(&home, |g| g.disable("kit").map(|()| ((), true))).unwrap();
    let mut output = Vec::new();
    let list = format!(
        "{}\n",
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })
    );
    crate::mcp::bridge(
        tokio::io::BufReader::new(list.as_bytes()),
        &mut output,
        &url,
        host.trim(),
        Some(folder.clone()),
    )
    .await
    .unwrap();
    let reply: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(reply["result"]["tools"], json!([]));

    let audit = std::fs::read_to_string(home.join("apps").join("audit.jsonl")).unwrap();
    assert!(audit.contains("tool:add") && audit.contains("in=10 out=5"));
    assert!(!audit.contains("the build uses bun"));
    stop.cancel();
    let _ = std::fs::remove_dir_all(&home);
}

#[tokio::test]
async fn a_connection_is_one_app_and_loses_its_rights_when_the_app_is_paired_again() {
    let home = temp_home("stale");
    let bound = bind(&home, Arc::new(Fake::default()), 0).await.unwrap();
    let addr = bound.addr();
    let stop = CancellationToken::new();
    tokio::spawn(bound.run(stop.clone()));
    let mut old = open(addr).await;
    rpc(&mut old, 1, "hello", hello(None)).await;
    // The same connection cannot also become another app.
    let mut other = hello(None);
    other["manifest"]["id"] = json!("other");
    assert_eq!(
        rpc(&mut old, 2, "hello", other).await["error"]["code"],
        wire::code::UNAUTHORIZED
    );
    // Revoked, then paired and approved again by someone else: the idle old connection gets nothing.
    Grants::update(&home, |g| g.revoke("kit").map(|()| ((), true))).unwrap();
    let mut new = open(addr).await;
    rpc(&mut new, 1, "hello", hello(None)).await;
    Grants::update(&home, |g| {
        g.approve("kit", &[], &[], Some(&crate::grants::code_of(g, "kit")))
            .map(|()| ((), true))
    })
    .unwrap();
    let ask = json!({ "workspace": ".", "query": "x" });
    assert_eq!(
        rpc(&mut old, 3, "memory.search", ask.clone()).await["error"]["code"],
        wire::code::UNAUTHORIZED
    );
    assert_ne!(
        rpc(&mut new, 2, "memory.search", ask).await["error"]["code"],
        wire::code::UNAUTHORIZED
    );
    stop.cancel();
    let _ = std::fs::remove_dir_all(&home);
}

#[tokio::test]
async fn a_tool_that_never_answers_holds_up_nothing_else() {
    let home = temp_home("slow");
    let bound = bind(&home, Arc::new(Fake::default()), 0).await.unwrap();
    let addr = bound.addr();
    let stop = CancellationToken::new();
    tokio::spawn(bound.run(stop.clone()));
    let mut ws = open(addr).await;
    rpc(&mut ws, 1, "hello", hello(None)).await;
    Grants::update(&home, |g| {
        g.approve("kit", &[], &[], Some(&crate::grants::code_of(g, "kit")))?;
        Ok(((), true))
    })
    .unwrap();
    let ok = rpc(
        &mut ws,
        2,
        "tools.register",
        json!({ "tools": [{ "name": "slow" }] }),
    )
    .await;
    assert_eq!(ok["result"]["registered"], 1);
    // The app hears the call and never answers.
    let host = std::fs::read_to_string(host_token_path(&home)).unwrap();
    let input = format!(
        "{}\n{}\n",
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "kit__slow", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }),
    );
    let mut output = Vec::new();
    crate::mcp::bridge(
        tokio::io::BufReader::new(input.as_bytes()),
        &mut output,
        &format!("ws://{addr}"),
        host.trim(),
        None,
    )
    .await
    .unwrap();
    let replies: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    // The ping is answered first; the call ends when its time is up.
    assert_eq!(replies[0]["id"], 2);
    assert_eq!(replies[1]["result"]["isError"], true);
    drop(ws);
    stop.cancel();
    let _ = std::fs::remove_dir_all(&home);
}

#[tokio::test]
async fn one_server_per_home_and_each_cleans_only_its_own_files() {
    let home = temp_home("one");
    let first = bind(&home, Arc::new(Fake::default()), 0).await.unwrap();
    let stop = CancellationToken::new();
    let run = tokio::spawn(first.run(stop.clone()));
    assert!(bind(&home, Arc::new(Fake::default()), 0).await.is_err());
    // Another server's files (written after a crash, say) are not this one's to remove.
    std::fs::write(host_token_path(&home), "not-mine").unwrap();
    stop.cancel();
    run.await.unwrap();
    assert!(!endpoint_path(&home).exists());
    assert!(host_token_path(&home).exists());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn tools_are_offered_only_where_the_app_was_approved() {
    let home = temp_home("scope");
    let inside = home.join("proj");
    let outside = home.join("other");
    std::fs::create_dir_all(inside.join("sub")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    let mut g = Grants::default();
    let folder = crate::grants::plain_path(std::fs::canonicalize(&inside).unwrap())
        .display()
        .to_string();
    let manifest = crate::Manifest {
        id: "kit".into(),
        name: "Kit".into(),
        version: "1".into(),
        capabilities: vec![crate::Capability::Tools],
        icon: None,
    };
    g.hello(&manifest, None, "tok");
    g.approve(
        "kit",
        &[],
        std::slice::from_ref(&folder),
        Some(&crate::grants::code_of(&g, "kit")),
    )
    .unwrap();
    let ok = |w: Option<&str>| super::more::in_scope(&g, "kit", w);
    assert!(!ok(None), "no folder known offers nothing");
    assert!(ok(Some(inside.to_str().unwrap())));
    assert!(ok(Some(inside.join("sub").to_str().unwrap())));
    assert!(!ok(Some(outside.to_str().unwrap())));
    assert!(!ok(Some(inside.join("..").join("other").to_str().unwrap())));
    let _ = std::fs::remove_dir_all(&home);
}

#[derive(Default)]
struct Quick;

impl Runner for Quick {
    fn start(
        &self,
        spec: RunSpec,
        events: mpsc::UnboundedSender<SessionEvent>,
        _: CancellationToken,
    ) -> Result<(), String> {
        // What the server tells the run is what the person granted: nothing wider.
        assert!(!spec.network && !spec.write_outside);
        let _ = events.send(SessionEvent::Done);
        Ok(())
    }
    fn complete(
        &self,
        _: Complete,
        _: mpsc::UnboundedSender<String>,
        _: CancellationToken,
    ) -> Later<Completion> {
        Box::pin(async { Err("no".into()) })
    }
    fn remember(&self, _: PathBuf, _: String, _: String) -> Later<()> {
        Box::pin(async { Ok(()) })
    }
    fn recall(&self, _: PathBuf, _: String, _: usize) -> Later<Vec<String>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

#[tokio::test]
async fn a_panel_needs_its_capability_and_a_session_can_be_continued_after_a_restart() {
    let home = temp_home("panel");
    let project = home.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let folder = crate::grants::plain_path(std::fs::canonicalize(&project).unwrap())
        .display()
        .to_string();
    let bound = bind(&home, Arc::new(Quick), 0).await.unwrap();
    let addr = bound.addr();
    let stop = CancellationToken::new();
    tokio::spawn(bound.run(stop.clone()));
    let manifest = |caps: Value| {
        json!({ "api_version": crate::API_VERSION, "token": null,
            "manifest": { "id": "kit", "name": "Kit", "version": "1", "capabilities": caps } })
    };
    let mut ws = open(addr).await;
    let token = rpc(
        &mut ws,
        1,
        "hello",
        manifest(json!(["panels", "agent_sessions", "model_routing"])),
    )
    .await["result"]["token"]
        .as_str()
        .unwrap()
        .to_owned();
    Grants::update(&home, |g| {
        g.approve(
            "kit",
            &[crate::Capability::ModelRouting],
            std::slice::from_ref(&folder),
            Some(&crate::grants::code_of(g, "kit")),
        )
        .map(|()| ((), true))
    })
    .unwrap();
    let again = |token: &str| {
        let mut m = manifest(json!(["panels", "agent_sessions", "model_routing"]));
        m["token"] = json!(token);
        m
    };
    let mut ws = open(addr).await;
    rpc(&mut ws, 1, "hello", again(&token)).await;
    let set = rpc(
        &mut ws,
        2,
        "panel.set",
        json!({ "title": "Build", "text": "green" }),
    )
    .await;
    assert!(set["error"].is_null(), "{set}");
    let panels = crate::panels::list(&home);
    assert_eq!(
        (panels[0].app.as_str(), panels[0].text.as_str()),
        ("kit", "green")
    );
    // A board, and a button the person pressed on one of its cards, handed back once.
    let board = rpc(
        &mut ws,
        20,
        "panel.set",
        json!({ "title": "Board", "columns": [{ "title": "Todo", "cards": [{ "id": "7", "title": "Ship", "actions": ["Done"] }] }] }),
    )
    .await;
    assert!(board["error"].is_null(), "{board}");
    assert_eq!(crate::panels::list(&home)[0].columns[0].cards[0].id, "7");
    crate::panels::press(&home, "kit", "7", "Done").unwrap();
    let pressed = rpc(&mut ws, 21, "panel.actions", json!({})).await;
    assert_eq!(pressed["result"]["presses"][0]["card"], "7", "{pressed}");
    let again_pressed = rpc(&mut ws, 22, "panel.actions", json!({})).await;
    assert!(
        again_pressed["result"]["presses"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    rpc(&mut ws, 3, "panel.clear", json!({})).await;
    assert!(crate::panels::list(&home).is_empty());

    // Files live under the app's own folder in Vivianne's home, one place per project, and only for a project it was given.
    let own = rpc(&mut ws, 30, "store.dir", json!({})).await;
    let own = std::path::PathBuf::from(own["result"]["path"].as_str().unwrap());
    assert!(own.starts_with(home.join("apps").join("kit")) && own.is_dir());
    let mine = rpc(&mut ws, 31, "store.dir", json!({ "project": folder })).await;
    let mine = std::path::PathBuf::from(mine["result"]["path"].as_str().unwrap());
    assert!(mine.starts_with(home.join("apps").join("kit").join("projects")) && mine.is_dir());
    let other = rpc(
        &mut ws,
        32,
        "store.dir",
        json!({ "project": std::env::temp_dir() }),
    )
    .await;
    assert!(!other["error"].is_null(), "{other}");

    let started = rpc(
        &mut ws,
        4,
        "session.start",
        json!({ "workspace": folder, "provider": "p", "model": "m", "prompt": "hi" }),
    )
    .await;
    let sid = started["result"]["session_id"].as_str().unwrap().to_owned();
    assert!(crate::server::sessions::owned_by(&home, &sid, "kit"));
    stop.cancel();
    for _ in 0..100 {
        if !crate::server::endpoint_path(&home).exists() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    // A new server (a restart) still knows the session is this app's.
    let bound = bind(&home, Arc::new(Quick), 0).await.unwrap();
    let addr = bound.addr();
    let stop = CancellationToken::new();
    tokio::spawn(bound.run(stop.clone()));
    let mut ws = open(addr).await;
    rpc(&mut ws, 1, "hello", again(&token)).await;
    let more = rpc(
        &mut ws,
        2,
        "session.start",
        json!({ "workspace": folder, "provider": "p", "model": "m", "prompt": "more", "session_id": sid }),
    )
    .await;
    assert_eq!(more["result"]["session_id"], json!(sid), "{more}");
    let stranger = rpc(
        &mut ws,
        3,
        "session.start",
        json!({ "workspace": folder, "provider": "p", "model": "m", "prompt": "x", "session_id": "app-nope" }),
    )
    .await;
    assert_eq!(stranger["error"]["code"], wire::code::SESSION);
    stop.cancel();
    let _ = std::fs::remove_dir_all(&home);
}
