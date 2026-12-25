//! The Hindsight connection against a stand-in server on this machine: what is asked of it, and that what it answers
//! and is sent goes through Vivianne's own memory. No key is looked for and nothing leaves the machine.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use vivianne_core::Message;

use crate::hindsight::{self, Config, stand_in};

type Asked = Arc<Mutex<Vec<(String, Value)>>>;

/// A server that keeps each request's path and body, and answers a recall with one result.
async fn server(status: &'static str) -> (String, Asked) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let url = format!(
        "http://127.0.0.1:{}",
        listener.local_addr().expect("an address").port()
    );
    let asked: Asked = Arc::default();
    let seen = asked.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut read = Vec::new();
            let mut chunk = [0_u8; 4096];
            let (path, body) = loop {
                let n = socket.read(&mut chunk).await.unwrap_or(0);
                read.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&read).into_owned();
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length: usize = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().to_owned())
                        })
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                    if body.len() >= length || n == 0 {
                        let path = head
                            .split_whitespace()
                            .nth(1)
                            .unwrap_or_default()
                            .to_owned();
                        break (path, serde_json::from_str(body).unwrap_or(Value::Null));
                    }
                }
                if n == 0 {
                    break (String::new(), Value::Null);
                }
            };
            let answer = if path.ends_with("/recall") {
                json!({"results": [{"id": "r1", "text": "Releases go out on Fridays", "type": "world"}]})
            } else {
                json!({"success": true})
            }
            .to_string();
            seen.lock().expect("the list").push((path, body));
            let reply = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                answer.len()
            );
            let _ = socket.write_all(reply.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });
    (url, asked)
}

fn connected(url: &str, retain: bool) -> Config {
    Config {
        enabled: true,
        url: url.to_owned(),
        bank: "viv".to_owned(),
        retain,
    }
}

async fn memory_on() -> String {
    let dir = std::env::temp_dir().join(format!("viv-hindsight-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("a temp folder");
    let root = dir.to_string_lossy().into_owned();
    crate::enable(&root).await.expect("memory on");
    root
}

async fn wait_for(asked: &Asked, path: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some((_, body)) = asked
            .lock()
            .expect("the list")
            .iter()
            .find(|(p, _)| p == path)
        {
            return body.clone();
        }
        assert!(Instant::now() < deadline, "nothing came to {path}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn a_recall_takes_in_what_the_server_answers() {
    let (url, asked) = server("200 OK").await;
    let _on = stand_in::connect(connected(&url, false));
    let root = memory_on().await;
    let told = crate::capture::recall_context(&root, None, &[], "when do we release?", None)
        .await
        .expect("an answer");
    assert!(
        told.contains("[from Hindsight] Releases go out on Fridays"),
        "{told}"
    );
    let body = wait_for(&asked, "/v1/default/banks/viv/memories/recall").await;
    assert_eq!(body["query"], "when do we release?");
}

#[tokio::test]
async fn a_turns_note_and_a_saved_fact_are_sent_when_sending_is_on() {
    let (url, asked) = server("200 OK").await;
    let _on = stand_in::connect(connected(&url, true));
    let root = memory_on().await;
    crate::capture::capture_turn(
        &root,
        None,
        "tag it",
        &[Message::assistant("Tagged.", vec![])],
        None,
    )
    .await;
    let body = wait_for(&asked, "/v1/default/banks/viv/memories").await;
    assert_eq!(
        body["items"][0]["content"],
        "Asked: tag it. Result: Tagged."
    );
    assert_eq!(body["async"], true);
    asked.lock().expect("the list").clear();
    crate::remember(&root, "the branch is main", None, None)
        .await
        .expect("saved");
    let body = wait_for(&asked, "/v1/default/banks/viv/memories").await;
    assert_eq!(body["items"][0]["content"], "the branch is main");
}

#[tokio::test]
async fn nothing_is_sent_while_sending_is_off() {
    let (url, asked) = server("200 OK").await;
    let _on = stand_in::connect(connected(&url, false));
    let root = memory_on().await;
    crate::capture::capture_turn(
        &root,
        None,
        "tag it",
        &[Message::assistant("Tagged.", vec![])],
        None,
    )
    .await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(asked.lock().expect("the list").is_empty());
}

#[tokio::test]
async fn a_server_that_refuses_is_said_to_by_the_test_and_leaves_recall_working() {
    let (url, _) = server("401 Unauthorized").await;
    let _on = stand_in::connect(connected(&url, false));
    assert_eq!(
        hindsight::test(&connected(&url, false)).await,
        Err("the server refused the key".to_owned())
    );
    let root = memory_on().await;
    crate::remember(&root, "releases are tagged", None, None)
        .await
        .expect("saved");
    let hits = crate::recall(&root, "releases", None, None).await;
    assert_eq!(hits.len(), 1, "{hits:?}");
}

#[tokio::test]
async fn a_server_that_never_answers_does_not_hold_up_a_reply() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let url = format!(
        "http://127.0.0.1:{}",
        listener.local_addr().expect("an address").port()
    );
    let _on = stand_in::connect(connected(&url, false));
    let root = memory_on().await;
    crate::capture::capture_turn(
        &root,
        None,
        "how do we release?",
        &[Message::assistant("By tagging.", vec![])],
        None,
    )
    .await;
    let asked = Instant::now();
    let told = crate::capture::recall_context(&root, None, &[], "release", None)
        .await
        .expect("the local note");
    assert!(told.contains("By tagging."), "{told}");
    assert!(
        // Each call to the silent server waits at most 4 s, and the suite runs other tests at once: it must be bounded, not instant.
        asked.elapsed() < Duration::from_secs(16),
        "{:?}",
        asked.elapsed()
    );
}
