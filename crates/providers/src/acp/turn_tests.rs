//! Tests for `turn.rs`.

use super::super::conn::testing::{Peer, harness, peer};
use super::*;

const SESSION: &str = "s1";

fn thread() -> String {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    format!(
        "turn-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    )
}

/// A connection that has finished `initialize` as an agent of `version` with `caps`.
async fn ready(version: u64, caps: Value) -> (Arc<Conn>, Peer) {
    let (conn, mut agent) = peer("mock");
    let asked = tokio::spawn({
        let conn = conn.clone();
        async move { super::super::conn::handshake(&conn, &harness("a")).await }
    });
    agent.hello_version(version, caps, json!([])).await;
    assert!(asked.await.is_ok_and(|r| r.is_ok()));
    (conn, agent)
}

struct Started {
    turn: tokio::task::JoinHandle<TurnEnd>,
    events: mpsc::UnboundedReceiver<AcpEvent>,
    cancel: CancellationToken,
}

fn start(conn: &Arc<Conn>, text: &str, plan_mode: bool, bypass: bool) -> Started {
    let (tx, events) = mpsc::unbounded_channel();
    let cancel = CancellationToken::new();
    let (conn, thread, stop, who) = (conn.clone(), thread(), cancel.clone(), harness("a"));
    let prompt = vec![PromptPart::Text(text.to_owned())];
    let turn = tokio::spawn(async move {
        let request = TurnRequest {
            prompt: &prompt,
            earlier: &[],
            plan_mode,
            bypass,
            mcp_servers: &[],
            own: None,
        };
        let end = run(&conn, &who, SESSION, &thread, &request, &tx, &stop).await;
        forget_session(&session_key(&thread, "a"), SESSION);
        end
    });
    Started {
        turn,
        events,
        cancel,
    }
}

async fn collect(mut started: Started) -> (TurnEnd, Vec<AcpEvent>) {
    let end = started.turn.await.unwrap_or(TurnEnd {
        outcome: Outcome::Failed("task".into()),
        reply: String::new(),
    });
    let mut events = Vec::new();
    while let Ok(event) = started.events.try_recv() {
        events.push(event);
    }
    (end, events)
}

async fn finish_v1(agent: &mut Peer, prompt: &Value, reason: &str) {
    agent
        .answer(&prompt["id"], json!({ "stopReason": reason }))
        .await;
}

#[tokio::test]
async fn a_reply_streams_and_the_v1_answer_ends_the_turn() {
    let (conn, mut agent) = ready(1, json!({})).await;
    let started = start(&conn, "hi", false, false);
    let prompt = agent.prompt().await;
    assert_eq!(prompt["params"]["prompt"][0]["text"], "hi");
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "agent_message_chunk", "content": {"text": "Hel"}}),
        )
        .await;
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "agent_message_chunk", "content": {"text": "lo"}}),
        )
        .await;
    finish_v1(&mut agent, &prompt, "end_turn").await;
    let (end, events) = collect(started).await;
    assert_eq!(
        end,
        TurnEnd {
            outcome: Outcome::Finished,
            reply: "Hello".into()
        }
    );
    assert!(
        matches!(&events[..], [AcpEvent::Text(a), AcpEvent::Text(b)] if a == "Hel" && b == "lo")
    );
}

#[tokio::test]
async fn a_v2_turn_ends_when_the_session_goes_idle_not_when_the_prompt_is_taken() {
    let (conn, mut agent) = ready(2, json!({})).await;
    let started = start(&conn, "go", false, false);
    let prompt = agent.prompt().await;
    agent.answer(&prompt["id"], json!({})).await;
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "state_update", "state": "running"}),
        )
        .await;
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "agent_message_chunk", "content": {"text": "working"}}),
        )
        .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(
        !started.turn.is_finished(),
        "taking the prompt is not the end of the turn"
    );
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "state_update", "state": "idle"}),
        )
        .await;
    let (end, events) = collect(started).await;
    assert_eq!(end.outcome, Outcome::Finished);
    assert!(matches!(&events[..], [AcpEvent::Text(t)] if t == "working"));
}

#[tokio::test]
async fn a_subagent_session_going_idle_does_not_end_its_parents_turn() {
    let (conn, mut agent) = ready(2, json!({})).await;
    let started = start(&conn, "go", false, false);
    let prompt = agent.prompt().await;
    agent.answer(&prompt["id"], json!({})).await;
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "state_update", "state": "running"}),
        )
        .await;
    agent.update("child-1", json!({"sessionUpdate": "state_update", "state": "running", "parentSessionId": SESSION})).await;
    agent
        .update(
            "child-1",
            json!({"sessionUpdate": "state_update", "state": "idle", "parentSessionId": SESSION}),
        )
        .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(
        !started.turn.is_finished(),
        "a subagent finishing is not the end of the parent's turn"
    );
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "agent_message_chunk", "content": {"text": "step 8"}}),
        )
        .await;
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "state_update", "state": "idle"}),
        )
        .await;
    let (end, events) = collect(started).await;
    assert_eq!(end.outcome, Outcome::Finished);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AcpEvent::Text(t) if t == "step 8")),
        "{events:?}"
    );
}

#[tokio::test]
async fn a_v2_idle_that_names_an_error_fails_the_turn_with_its_message() {
    let (conn, mut agent) = ready(2, json!({})).await;
    let started = start(&conn, "go", false, false);
    let prompt = agent.prompt().await;
    agent.answer(&prompt["id"], json!({})).await;
    agent.update(SESSION, json!({"sessionUpdate": "state_update", "state": "idle", "stopReason": "error", "error": {"message": "quota used up"}})).await;
    let (end, _) = collect(started).await;
    assert_eq!(end.outcome, Outcome::Failed("Mock: quota used up".into()));
}

#[tokio::test]
async fn a_tool_call_becomes_a_start_and_an_end_and_an_edit_carries_its_diff() {
    let (conn, mut agent) = ready(1, json!({})).await;
    let started = start(&conn, "edit", false, false);
    let prompt = agent.prompt().await;
    agent.update(SESSION, json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "kind": "execute", "title": "cargo test"})).await;
    agent.update(SESSION, json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "ok"}}]})).await;
    agent.update(SESSION, json!({"sessionUpdate": "tool_call", "toolCallId": "t2", "kind": "edit", "status": "completed", "content": [{"type": "diff", "path": "a.rs", "oldText": "x", "newText": "y"}]})).await;
    finish_v1(&mut agent, &prompt, "end_turn").await;
    let (_, events) = collect(started).await;
    assert!(
        matches!(&events[0], AcpEvent::ToolStart { name, args, .. } if name == "bash" && args["command"] == "cargo test")
    );
    assert!(
        matches!(&events[1], AcpEvent::ToolEnd { output, is_error: false, .. } if output == "ok")
    );
    assert!(
        matches!(&events[3], AcpEvent::ToolEnd { name, args, .. } if name == "edit" && args["old_string"] == "x" && args["new_string"] == "y")
    );
}

#[tokio::test]
async fn the_plan_is_shown_and_removing_it_empties_it() {
    let (conn, mut agent) = ready(2, json!({})).await;
    let started = start(&conn, "plan", false, false);
    let prompt = agent.prompt().await;
    agent.answer(&prompt["id"], json!({})).await;
    agent.update(SESSION, json!({"sessionUpdate": "plan_update", "plan": {"planId": "p1", "type": "items", "entries": [{"content": "Read", "status": "completed"}]}})).await;
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "plan_removed", "planId": "other"}),
        )
        .await;
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "plan_removed", "planId": "p1"}),
        )
        .await;
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "state_update", "state": "idle"}),
        )
        .await;
    let (_, events) = collect(started).await;
    assert!(
        matches!(&events[..], [AcpEvent::Plan(a), AcpEvent::Plan(b)] if a == "[x] Read" && b.is_empty())
    );
}

#[tokio::test]
async fn a_permission_goes_to_the_user_and_grants_once() {
    let (conn, mut agent) = ready(1, json!({})).await;
    let mut started = start(&conn, "write", false, false);
    let prompt = agent.prompt().await;
    let options = json!([{"kind": "allow_always", "optionId": "always"}, {"kind": "allow_once", "optionId": "once"}, {"kind": "reject_once", "optionId": "no"}]);
    agent.send(json!({"jsonrpc": "2.0", "id": 50, "method": "session/request_permission", "params": {"toolCall": {"toolCallId": "t", "kind": "edit", "title": "Edit a.rs"}, "options": options}})).await;
    let Some(AcpEvent::Permission(request)) = started.events.recv().await else {
        panic!("no request")
    };
    assert_eq!(
        (request.tool.name.as_str(), request.why.as_deref()),
        ("edit", Some("Mock wants to: Edit a.rs"))
    );
    request.answer(true);
    let answer = agent.recv().await;
    assert_eq!(
        (
            answer["id"].as_u64(),
            answer["result"]["outcome"]["optionId"].as_str()
        ),
        (Some(50), Some("once"))
    );
    finish_v1(&mut agent, &prompt, "end_turn").await;
    assert_eq!(collect(started).await.0.outcome, Outcome::Finished);
}

#[tokio::test]
async fn refusing_picks_the_reject_option() {
    let (conn, mut agent) = ready(1, json!({})).await;
    let mut started = start(&conn, "write", false, false);
    let prompt = agent.prompt().await;
    let options = json!([{"kind": "allow_once", "optionId": "once"}, {"kind": "reject_once", "optionId": "no"}]);
    agent.send(json!({"jsonrpc": "2.0", "id": 51, "method": "session/request_permission", "params": {"toolCall": {"toolCallId": "t", "kind": "execute"}, "options": options}})).await;
    let Some(AcpEvent::Permission(request)) = started.events.recv().await else {
        panic!("no request")
    };
    request.answer(false);
    assert_eq!(agent.recv().await["result"]["outcome"]["optionId"], "no");
    finish_v1(&mut agent, &prompt, "end_turn").await;
    collect(started).await;
}

#[tokio::test]
async fn reading_never_asks_and_plan_mode_refuses_a_change_without_asking() {
    let (conn, mut agent) = ready(1, json!({})).await;
    let started = start(&conn, "look", true, false);
    let prompt = agent.prompt().await;
    let options = json!([{"kind": "allow_once", "optionId": "once"}, {"kind": "reject_once", "optionId": "no"}]);
    agent.send(json!({"jsonrpc": "2.0", "id": 60, "method": "session/request_permission", "params": {"toolCall": {"toolCallId": "r", "kind": "read"}, "options": options}})).await;
    assert_eq!(agent.recv().await["result"]["outcome"]["optionId"], "once");
    agent.send(json!({"jsonrpc": "2.0", "id": 61, "method": "session/request_permission", "params": {"toolCall": {"toolCallId": "e", "kind": "edit"}, "options": options}})).await;
    assert_eq!(agent.recv().await["result"]["outcome"]["optionId"], "no");
    finish_v1(&mut agent, &prompt, "end_turn").await;
    let (_, events) = collect(started).await;
    assert!(
        events.iter().all(|e| !matches!(e, AcpEvent::Permission(_))),
        "the user was never asked"
    );
}

#[tokio::test]
async fn bypass_allows_a_change_without_asking() {
    let (conn, mut agent) = ready(1, json!({})).await;
    let started = start(&conn, "go", false, true);
    let prompt = agent.prompt().await;
    let options = json!([{"kind": "allow_once", "optionId": "once"}]);
    agent.send(json!({"jsonrpc": "2.0", "id": 62, "method": "session/request_permission", "params": {"toolCall": {"toolCallId": "e", "kind": "edit"}, "options": options}})).await;
    assert_eq!(agent.recv().await["result"]["outcome"]["optionId"], "once");
    finish_v1(&mut agent, &prompt, "end_turn").await;
    collect(started).await;
}

#[tokio::test]
async fn stop_withdraws_a_waiting_permission_and_tells_the_agent_it_was_cancelled() {
    let (conn, mut agent) = ready(1, json!({})).await;
    let mut started = start(&conn, "write", false, false);
    let prompt = agent.prompt().await;
    agent.send(json!({"jsonrpc": "2.0", "id": 70, "method": "session/request_permission", "params": {"toolCall": {"toolCallId": "t", "kind": "edit"}, "options": []}})).await;
    let Some(AcpEvent::Permission(_waiting)) = started.events.recv().await else {
        panic!("no request")
    };
    started.cancel.cancel();
    let mut seen = Vec::new();
    for _ in 0..3 {
        if let Some(frame) = agent.next_within(500).await {
            seen.push(frame);
        }
    }
    assert!(
        seen.iter().any(|f| f["method"] == "session/cancel"),
        "{seen:?}"
    );
    assert!(
        seen.iter()
            .any(|f| f["id"] == 70 && f["result"]["outcome"]["outcome"] == "cancelled"),
        "{seen:?}"
    );
    finish_v1(&mut agent, &prompt, "cancelled").await;
    assert_eq!(collect(started).await.0.outcome, Outcome::Stopped);
}

#[tokio::test]
async fn stopping_a_v2_session_cancels_then_closes_it() {
    let (conn, mut agent) = ready(2, json!({"session": {}})).await;
    *conn.session.lock().await = Some(SESSION.to_owned());
    let started = start(&conn, "go", false, false);
    let prompt = agent.prompt().await;
    agent.answer(&prompt["id"], json!({})).await;
    started.cancel.cancel();
    let mut methods = Vec::new();
    while methods.len() < 2 {
        let Some(frame) = agent.next_within(1000).await else {
            break;
        };
        if let Some(method) = frame["method"].as_str() {
            methods.push(method.to_owned());
            if method == "session/close" {
                agent.answer(&frame["id"], json!({})).await;
            }
        }
    }
    assert!(
        methods.contains(&"session/cancel".to_owned())
            && methods.contains(&"session/close".to_owned()),
        "{methods:?}"
    );
    agent
        .update(
            SESSION,
            json!({"sessionUpdate": "state_update", "state": "idle", "stopReason": "cancelled"}),
        )
        .await;
    assert_eq!(collect(started).await.0.outcome, Outcome::Stopped);
    assert!(
        conn.session.lock().await.is_none(),
        "a closed session is not reused"
    );
}

#[tokio::test]
async fn a_turn_that_ignores_stop_is_ended_when_its_time_is_up() {
    let (conn, mut agent) = ready(1, json!({})).await;
    conn.stop_kill_after.store(50, Ordering::SeqCst);
    let started = start(&conn, "hang", false, false);
    let _prompt = agent.prompt().await;
    started.cancel.cancel();
    let (end, _) = collect(started).await;
    assert_eq!(end.outcome, Outcome::Stopped);
    assert!(
        !conn.is_alive(),
        "the agent is treated as gone, so the next turn starts a new one"
    );
}

#[tokio::test]
async fn a_peer_that_dies_after_stop_is_a_stopped_turn_not_an_error() {
    let (conn, mut agent) = ready(1, json!({})).await;
    let started = start(&conn, "go", false, false);
    let _prompt = agent.prompt().await;
    started.cancel.cancel();
    drop(agent);
    assert_eq!(collect(started).await.0.outcome, Outcome::Stopped);
}

#[tokio::test]
async fn a_failure_carries_what_the_agent_said_on_stderr() {
    let (conn, mut agent) = ready(1, json!({})).await;
    conn.remember_for_test("boom: cannot open the project");
    let started = start(&conn, "go", false, false);
    let _prompt = agent.prompt().await;
    drop(agent);
    let (end, _) = collect(started).await;
    let Outcome::Failed(why) = end.outcome else {
        panic!("not a failure")
    };
    assert!(
        why.contains("the agent exited") && why.contains("cannot open the project"),
        "{why}"
    );
}

#[tokio::test]
async fn the_conversation_before_the_agent_joined_is_handed_over_once() {
    let (conn, mut agent) = ready(1, json!({})).await;
    let (tx, _events) = mpsc::unbounded_channel();
    let earlier = [
        Line {
            who: "User",
            text: "what is 2+2".into(),
        },
        Line {
            who: "Assistant",
            text: "4".into(),
        },
    ];
    let (turn_conn, who, stop) = (conn.clone(), harness("a"), CancellationToken::new());
    let turn = tokio::spawn(async move {
        let prompt = [PromptPart::Text("and 3+3?".into())];
        let request = TurnRequest {
            prompt: &prompt,
            earlier: &earlier,
            plan_mode: false,
            bypass: false,
            mcp_servers: &[],
            own: None,
        };
        let thread = thread();
        let end = run(&turn_conn, &who, SESSION, &thread, &request, &tx, &stop).await;
        forget_session(&session_key(&thread, "a"), SESSION);
        end
    });
    let prompt = agent.prompt().await;
    let parts = prompt["params"]["prompt"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        parts[0]["text"]
            .as_str()
            .is_some_and(|t| t.contains("User: what is 2+2") && t.contains("Assistant: 4"))
    );
    assert_eq!(parts[1]["text"], "and 3+3?");
    finish_v1(&mut agent, &prompt, "end_turn").await;
    let _ = turn.await;
    assert_eq!(
        conn.seen.load(Ordering::SeqCst),
        3,
        "what it has seen now includes this exchange"
    );
}

#[tokio::test]
async fn a_slash_command_goes_first_with_nothing_before_it() {
    let (conn, mut agent) = ready(1, json!({})).await;
    let earlier = [Line {
        who: "User",
        text: "hi".into(),
    }];
    let (tx, _events) = mpsc::unbounded_channel();
    let (turn_conn, who, stop) = (conn.clone(), harness("a"), CancellationToken::new());
    let turn = tokio::spawn(async move {
        let prompt = [PromptPart::Text("/review".into())];
        let request = TurnRequest {
            prompt: &prompt,
            earlier: &earlier,
            plan_mode: false,
            bypass: false,
            mcp_servers: &[],
            own: None,
        };
        let thread = thread();
        let end = run(&turn_conn, &who, SESSION, &thread, &request, &tx, &stop).await;
        forget_session(&session_key(&thread, "a"), SESSION);
        end
    });
    let prompt = agent.prompt().await;
    assert_eq!(prompt["params"]["prompt"].as_array().map(Vec::len), Some(1));
    finish_v1(&mut agent, &prompt, "end_turn").await;
    let _ = turn.await;
}

#[test]
fn a_v2_turn_is_settled_only_when_it_is_taken_quiet_and_idle() {
    assert!(turn_settled(Some("idle"), true, 0));
    assert!(!turn_settled(Some("idle"), false, 0), "not yet taken");
    assert!(!turn_settled(Some("idle"), true, 1), "a dialog is open");
    assert!(!turn_settled(Some("running"), true, 0));
    assert!(!turn_settled(None, true, 0));
    assert!(
        !turn_settled(Some("something new"), true, 0),
        "an unknown state is never idle"
    );
}

#[test]
fn a_turns_usage_counts_tokens_and_the_cost_it_added() {
    assert!(turn_usage(&json!({}), None).is_none());
    let usage = turn_usage(
        &json!({"usage": {"inputTokens": 10, "outputTokens": 5}}),
        Some(0.25),
    );
    assert!(
        usage
            .as_ref()
            .is_some_and(|u| u.input == 10 && u.output == 5 && u.total_tokens == 15)
    );
    assert_eq!(usage.and_then(|u| u.cost).map(|c| c.total), Some(0.25));
}
