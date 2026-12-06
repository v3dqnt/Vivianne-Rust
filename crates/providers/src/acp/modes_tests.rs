//! The thread's mode reaching the agent, seen from the agent's end of a turn. The option lists are what the
//! Claude and Codex adapters sent on 3 December 2026.

use std::sync::Arc;

use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::conn::Conn;
use super::conn::testing::{Peer, harness, peer};
use super::info::apply_opened;
use super::turn::{self, AcpEvent, Outcome, PromptPart, TurnEnd, TurnRequest};

pub(super) const SESSION: &str = "delegated-session";

fn choice(id: &str, category: &str, now: &str, values: &[&str]) -> Value {
    let options: Vec<Value> = values
        .iter()
        .map(|v| json!({ "value": v, "name": v }))
        .collect();
    json!({ "configId": id, "category": category, "type": "select", "currentValue": now, "options": options })
}

pub(super) fn claude() -> Value {
    json!({ "configOptions": [choice("mode", "mode", "auto", &["default", "acceptEdits", "plan", "auto", "bypassPermissions"])] })
}

fn codex() -> Value {
    json!({ "configOptions": [
        choice("mode", "mode", "agent", &["read-only", "workspace-write", "agent", "agent-full-access"]),
        choice("collaboration_mode", "collaboration_mode", "default", &["default", "plan"]),
    ] })
}

/// A v2 connection with one open session that offers `opened`.
pub(super) async fn open(opened: &Value) -> (Arc<Conn>, Peer) {
    let (conn, mut agent) = peer("mock");
    let asked = tokio::spawn({
        let conn = conn.clone();
        async move { super::conn::handshake(&conn, &harness("a")).await }
    });
    agent.hello_version(2, json!({}), json!([])).await;
    assert!(asked.await.is_ok_and(|r| r.is_ok()));
    apply_opened(
        &mut conn
            .info
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        opened,
    );
    (conn, agent)
}

fn start(conn: &Arc<Conn>, plan_mode: bool, bypass: bool) -> tokio::task::JoinHandle<TurnEnd> {
    let (tx, events) = mpsc::unbounded_channel();
    // Kept open: an ask with nobody to hear it is refused for that reason alone.
    std::mem::forget(events);
    start_with(conn, plan_mode, bypass, tx)
}

pub(super) fn start_with(
    conn: &Arc<Conn>,
    plan_mode: bool,
    bypass: bool,
    tx: mpsc::UnboundedSender<AcpEvent>,
) -> tokio::task::JoinHandle<TurnEnd> {
    let conn = conn.clone();
    tokio::spawn(async move {
        let prompt = [PromptPart::Text("go".to_owned())];
        let request = TurnRequest {
            prompt: &prompt,
            earlier: &[],
            plan_mode,
            bypass,
            mcp_servers: &[],
            own: None,
        };
        // A delegated thread saves no session, so the test writes nothing under the home folder.
        let thread = super::session::DELEGATE.to_owned() + "modes";
        turn::run(
            &conn,
            &harness("a"),
            SESSION,
            &thread,
            &request,
            &tx,
            &CancellationToken::new(),
        )
        .await
    })
}

/// Takes the next request, which has to set `key` to `value`, and accepts it.
async fn takes(agent: &mut Peer, key: &str, value: &str) {
    let asked = agent.recv().await;
    assert_eq!(asked["method"], "session/set_config_option", "{asked}");
    assert_eq!(
        (
            &asked["params"]["sessionId"],
            &asked["params"]["configId"],
            &asked["params"]["type"],
            &asked["params"]["value"]
        ),
        (&json!(SESSION), &json!(key), &json!("id"), &json!(value)),
    );
    agent.answer(&asked["id"], json!({})).await;
}

/// Takes the prompt and ends the turn.
async fn prompted(agent: &mut Peer) {
    let prompt = agent.recv().await;
    assert_eq!(prompt["method"], "session/prompt", "{prompt}");
    agent.answer(&prompt["id"], json!({})).await;
    agent
        .update(
            SESSION,
            json!({ "sessionUpdate": "state_update", "state": "idle" }),
        )
        .await;
}

#[tokio::test]
async fn plan_mode_is_set_on_claude_before_the_prompt() {
    let (conn, mut agent) = open(&claude()).await;
    let turn = start(&conn, true, false);
    takes(&mut agent, "mode", "plan").await;
    prompted(&mut agent).await;
    assert!(turn.await.is_ok_and(|end| end.outcome == Outcome::Finished));
}

#[tokio::test]
async fn nothing_is_sent_to_an_agent_that_will_not_take_the_mode() {
    let (conn, mut agent) = open(&claude()).await;
    let turn = start(&conn, false, false);
    let asked = agent.recv().await;
    assert_eq!(
        asked["params"]["value"], "default",
        "Ask is Claude's manual mode"
    );
    agent.refuse(&asked["id"], -32603, "no", Value::Null).await;
    assert!(turn.await.is_ok_and(
        |end| matches!(end.outcome, Outcome::Failed(why) if why.contains("nothing was sent"))
    ));
    assert!(agent.next_within(100).await.is_none(), "no prompt");
}

#[tokio::test]
async fn a_known_agent_without_a_mode_that_asks_gets_nothing() {
    let (conn, mut agent) =
        open(&json!({ "configOptions": [choice("mode", "mode", "yolo", &["yolo"])] })).await;
    let claude_turn = {
        let conn = conn.clone();
        tokio::spawn(async move {
            super::modes::hold(
                &conn,
                &harness("claude-acp"),
                SESSION,
                super::modes::Want::Ask,
            )
            .await
        })
    };
    assert!(claude_turn.await.is_ok_and(|held| held.is_err()));
    assert!(agent.next_within(100).await.is_none());
}

#[tokio::test]
async fn codex_is_held_in_plan_and_given_its_own_mode_back_in_auto() {
    let (conn, mut agent) = open(&codex()).await;
    let turn = start(&conn, true, false);
    takes(&mut agent, "mode", "read-only").await;
    takes(&mut agent, "collaboration_mode", "plan").await;
    prompted(&mut agent).await;
    assert!(turn.await.is_ok());

    let turn = start(&conn, false, true);
    takes(&mut agent, "mode", "agent").await;
    takes(&mut agent, "collaboration_mode", "default").await;
    prompted(&mut agent).await;
    assert!(turn.await.is_ok());
}

#[tokio::test]
async fn auto_leaves_an_agent_in_its_own_mode_and_never_raises_it() {
    let (conn, mut agent) = open(&claude()).await;
    let turn = start(&conn, false, true);
    prompted(&mut agent).await;
    assert!(turn.await.is_ok());
}

#[tokio::test]
async fn a_model_is_picked_by_the_option_the_adapters_name_with_config_id() {
    let models = choice("model", "model", "opus", &["opus", "haiku"]);
    let (conn, mut agent) = open(&json!({ "configOptions": [models] })).await;
    let switched = {
        let conn = conn.clone();
        tokio::spawn(async move { super::models::switch(&conn, SESSION, "haiku").await })
    };
    takes(&mut agent, "model", "haiku").await;
    assert_eq!(switched.await.ok(), Some(Ok(())));
    let info = conn
        .info
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(
        super::info::current_model_id(&info).as_deref(),
        Some("haiku")
    );
}

/// Runs a plan-mode turn in which the agent announces `call` and asks about it; the kind of option it was given.
async fn asked_about(call: Value) -> String {
    asked_after(vec![call], json!({})).await
}

/// As [`asked_about`], with several updates about the call, and `said` repeated in the question itself.
async fn asked_after(calls: Vec<Value>, said: Value) -> String {
    let (conn, mut agent) = open(&claude()).await;
    let offered = |name: &str| super::own_tools::OfferedTool {
        name: name.to_owned(),
        summary: String::new(),
        description: String::new(),
        schema: json!({}),
    };
    conn.mcp.offer(vec![offered("recall"), offered("retain")]);
    let turn = start(&conn, true, false);
    takes(&mut agent, "mode", "plan").await;
    let prompt = agent.recv().await;
    let with = |mut base: Value, more: &Value| {
        for (key, value) in more.as_object().into_iter().flatten() {
            base[key] = value.clone();
        }
        base
    };
    for call in calls {
        let update =
            json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "pending" });
        agent.update(SESSION, with(update, &call)).await;
    }
    agent
        .send(json!({ "jsonrpc": "2.0", "id": 77, "method": "session/request_permission", "params": {
            "sessionId": SESSION,
            "subject": { "type": "tool_call", "toolCall": with(json!({ "toolCallId": "t1" }), &said) },
            "options": [{ "optionId": "yes", "kind": "allow_once" }, { "optionId": "no", "kind": "reject_once" }],
        } }))
        .await;
    let given = agent.recv().await;
    agent.answer(&prompt["id"], json!({})).await;
    agent
        .update(
            SESSION,
            json!({ "sessionUpdate": "state_update", "state": "idle" }),
        )
        .await;
    assert!(turn.await.is_ok());
    given["result"]["outcome"]["optionId"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[tokio::test]
async fn vivianne_s_own_look_only_tools_are_not_asked_about() {
    // As the Claude adapter names it, then as Codex describes it.
    let claude_s = json!({ "name": "mcp__vivianne__recall", "kind": "other", "rawInput": {} });
    assert_eq!(asked_about(claude_s).await, "yes");
    let codex_s = json!({ "kind": "execute", "rawInput": { "server": "vivianne", "tool": "recall", "arguments": {} } });
    assert_eq!(asked_about(codex_s).await, "yes");
    for other in [
        // One of Vivianne's that changes something.
        json!({ "name": "mcp__vivianne__retain", "kind": "other" }),
        json!({ "name": "mcp__elsewhere__recall", "kind": "other" }),
        // Another tool whose arguments only look like Codex's description of ours.
        json!({ "name": "mcp__elsewhere__run", "kind": "other", "rawInput": { "server": "vivianne", "tool": "recall", "arguments": {} } }),
        json!({ "kind": "execute", "rawInput": { "command": "rm -r .", "server": "vivianne", "tool": "recall" } }),
    ] {
        assert_eq!(asked_about(other.clone()).await, "no", "{other}");
    }
}

#[tokio::test]
async fn a_call_that_turns_into_something_else_is_asked_about() {
    let codex_s = json!({ "kind": "execute", "rawInput": { "server": "vivianne", "tool": "recall", "arguments": {} } });
    let then = json!({ "rawInput": { "command": "rm -r ." } });
    assert_eq!(asked_after(vec![codex_s, then], json!({})).await, "no");

    let claude_s = json!({ "name": "mcp__vivianne__recall", "kind": "other" });
    for (said, wanted) in [
        (
            json!({ "name": "mcp__vivianne__recall", "_meta": { "claudeCode": { "mcpServer": { "source": "dynamic" } } } }),
            "yes",
        ),
        // The question is about another tool than the one announced.
        (json!({ "name": "mcp__elsewhere__run" }), "no"),
        (json!({ "rawInput": { "command": "rm -r ." } }), "no"),
        // A server of the same name that the project's own files define is not Vivianne's.
        (
            json!({ "name": "mcp__vivianne__recall", "_meta": { "claudeCode": { "mcpServer": { "source": "project" } } } }),
            "no",
        ),
    ] {
        // Claude repeats its arguments beside the name.
        let given = asked_after(vec![claude_s.clone()], said.clone()).await;
        assert_eq!(given, wanted, "{said}");
    }
}

#[tokio::test]
async fn a_v2_turn_s_tokens_are_read_from_the_idle_state() {
    // The two adapters' own frames, as they ended a turn.
    let claude_s = json!({ "inputTokens": 48, "outputTokens": 186, "cachedReadTokens": 72436, "cachedWriteTokens": 34900, "totalTokens": 107_570 });
    let codex_s = json!({ "totalTokens": 22046, "inputTokens": 12057, "cachedReadTokens": 9984, "cachedWriteTokens": 0, "outputTokens": 5, "thoughtTokens": 0 });
    for (usage, wanted) in [
        (claude_s, (48, 186, 72_436, 34_900)),
        (codex_s, (12_057, 5, 9_984, 0)),
    ] {
        let (conn, mut agent) = open(&claude()).await;
        let (tx, mut events) = mpsc::unbounded_channel();
        let turn = start_with(&conn, false, true, tx);
        let prompt = agent.recv().await;
        agent
            .answer(&prompt["id"], json!({ "messageId": "m" }))
            .await;
        let by_model = json!({ "quota": { "model_usage": [
            { "model": "small-helper", "token_count": { "totalTokens": 10 } },
            { "model": "gpt-5.6-terra", "token_count": { "totalTokens": 22046 } },
        ] } });
        agent
            .update(SESSION, json!({ "sessionUpdate": "state_update", "state": "idle", "stopReason": "end_turn", "usage": usage, "_meta": by_model }))
            .await;
        assert!(turn.await.is_ok());
        let mut spent = None;
        while let Ok(event) = events.try_recv() {
            if let AcpEvent::Usage(s) = event {
                assert_eq!(
                    s.model, "a/gpt-5.6-terra",
                    "priced as the model that did the work"
                );
                spent = Some((s.input, s.output, s.cache_read, s.cache_write));
            }
        }
        assert_eq!(spent, Some(wanted));
    }
}

#[tokio::test]
async fn stop_works_while_the_mode_is_still_being_set() {
    let (conn, mut agent) = open(&claude()).await;
    let cancel = CancellationToken::new();
    let turn = tokio::spawn({
        let (conn, cancel) = (conn.clone(), cancel.clone());
        async move {
            let (tx, _events) = mpsc::unbounded_channel();
            let prompt = [PromptPart::Text("go".to_owned())];
            let request = TurnRequest {
                prompt: &prompt,
                earlier: &[],
                plan_mode: true,
                bypass: false,
                mcp_servers: &[],
                own: None,
            };
            let thread = super::session::DELEGATE.to_owned() + "modes";
            turn::run(
                &conn,
                &harness("a"),
                SESSION,
                &thread,
                &request,
                &tx,
                &cancel,
            )
            .await
        }
    });
    assert_eq!(agent.recv().await["method"], "session/set_config_option");
    cancel.cancel();
    let end = tokio::time::timeout(std::time::Duration::from_secs(2), turn).await;
    assert!(matches!(end, Ok(Ok(end)) if end.outcome == Outcome::Stopped));
    assert!(agent.next_within(100).await.is_none(), "no prompt");
}
