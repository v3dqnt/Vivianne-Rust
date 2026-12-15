//! Tests for `conn.rs`.

use super::testing::{harness, peer};
use super::*;

#[tokio::test]
async fn commands_listed_between_turns_are_kept() {
    let (conn, mut agent) = peer("mock");
    agent
        .update(
            "s",
            serde_json::json!({"sessionUpdate": "available_commands_update",
                "availableCommands": [{"name": "compact", "description": "d"}]}),
        )
        .await;
    let mut names = Vec::new();
    for _ in 0..100 {
        names = conn
            .info
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .commands
            .iter()
            .map(|c| c.name.clone())
            .collect();
        if !names.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(names, ["compact"]);
}

#[tokio::test]
async fn initialize_agrees_the_version_and_keeps_what_the_agent_can_do() {
    let (conn, mut agent) = peer("mock");
    let asked = tokio::spawn({
        let conn = conn.clone();
        async move { handshake(&conn, &harness("a")).await }
    });
    let hello = agent.hello().await;
    assert_eq!(hello["params"]["protocolVersion"], 2);
    assert_eq!(hello["params"]["info"]["name"], "vivianne");
    assert!(asked.await.is_ok_and(|r| r.is_ok()));
    assert!(conn.speaks_v2() && conn.takes_images());
}

#[tokio::test]
async fn a_v1_agent_is_read_from_v1s_fields() {
    let (conn, mut agent) = peer("mock");
    let asked = tokio::spawn({
        let conn = conn.clone();
        async move { handshake(&conn, &harness("a")).await }
    });
    agent
        .hello_version(
            1,
            json!({ "promptCapabilities": { "image": true } }),
            json!([]),
        )
        .await;
    assert!(asked.await.is_ok_and(|r| r.is_ok()));
    assert_eq!(conn.version(), 1);
    assert!(conn.takes_images());
}

#[tokio::test]
async fn an_agent_that_only_speaks_a_newer_version_names_it() {
    let (conn, mut agent) = peer("mock");
    let asked = tokio::spawn({
        let conn = conn.clone();
        async move { handshake(&conn, &harness("a")).await }
    });
    let msg = agent.recv().await;
    agent
        .refuse(
            &msg["id"],
            UNSUPPORTED_VERSION,
            "unsupported",
            json!({ "supported": [3, 4] }),
        )
        .await;
    let failure = asked
        .await
        .unwrap_or(Err(String::new()))
        .err()
        .unwrap_or_default();
    assert!(failure.contains("version 3, 4"), "{failure}");
}

#[tokio::test]
async fn an_answer_with_a_version_vivianne_does_not_speak_is_refused() {
    let (conn, mut agent) = peer("mock");
    let asked = tokio::spawn({
        let conn = conn.clone();
        async move { handshake(&conn, &harness("a")).await }
    });
    agent.hello_version(9, json!({}), json!([])).await;
    let failure = asked
        .await
        .unwrap_or(Err(String::new()))
        .err()
        .unwrap_or_default();
    assert!(failure.contains("version 9"), "{failure}");
}

#[tokio::test]
async fn a_request_that_times_out_leaves_no_waiting_slot_behind() {
    let (conn, mut agent) = peer("mock");
    let result = conn
        .request("slow", json!({}), Some(Duration::from_millis(30)))
        .await;
    assert!(result.is_err_and(|e| e.message.contains("didn't answer slow")));
    assert!(
        conn.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    );
    let _ = agent.recv().await;
}

#[tokio::test]
async fn a_permission_asked_outside_a_prompt_is_answered_as_cancelled() {
    let (_conn, mut agent) = peer("mock");
    agent.send(json!({ "jsonrpc": "2.0", "id": 7, "method": "session/request_permission", "params": {} })).await;
    let answer = agent.recv().await;
    assert_eq!(answer["id"], 7);
    assert_eq!(answer["result"]["outcome"]["outcome"], "cancelled");
}

#[tokio::test]
async fn requests_nothing_offers_are_refused_and_the_agents_exit_ends_waiting_calls() {
    let (conn, mut agent) = peer("mock");
    agent
        .send(json!({ "jsonrpc": "2.0", "id": 3, "method": "fs/read_text_file", "params": {} }))
        .await;
    let refused = agent.recv().await;
    assert_eq!(refused["error"]["code"], -32601);
    let waiting = tokio::spawn({
        let conn = conn.clone();
        async move { conn.request("later", json!({}), None).await }
    });
    let _ = agent.recv().await;
    drop(agent);
    let ended = waiting
        .await
        .map_or(None, |r| r.map(|_| ()).err().map(|e| e.message));
    assert_eq!(ended.as_deref(), Some("the agent exited"));
    assert!(!conn.is_alive());
}

#[test]
fn the_stderr_tail_keeps_only_the_newest() {
    let (stdin, _keep) = tokio::io::duplex(8);
    let (_unused, stdout) = tokio::io::duplex(8);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let Ok(runtime) = runtime else { return };
    runtime.block_on(async {
        let conn = wire(
            Box::new(stdin),
            Box::new(BufReader::new(stdout)),
            None,
            TreeKillOnDrop { pid: None },
            "t".into(),
        );
        for n in 0..2000 {
            conn.remember_stderr(&format!("line {n}"));
        }
        let tail = conn.stderr_tail();
        assert!(tail.chars().count() <= STDERR_TAIL_CHARS);
        assert!(tail.contains("line 1999") && !tail.contains("line 0\n"));
    });
}
