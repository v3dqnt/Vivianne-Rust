//! A long reply over a real connection: every piece of it arrives, however fast it comes, with letters and pictures cut
//! by the packets. Prints how fast it went (`--nocapture`).

use std::time::Instant;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use vivianne_ai::ai::api::anthropic::{stream, AnthropicOptions};
use vivianne_ai::ai::types::Context;
use vivianne_ai::events::Events;

const PIECES: usize = 20_000;

fn sse(value: &serde_json::Value) -> String {
    format!(
        "event: {}\ndata: {value}\n\n",
        value["type"].as_str().unwrap_or_default()
    )
}

/// The recorded reply: `PIECES` of text, then a tool call whose arguments come in as many.
fn reply() -> (String, String) {
    let mut said = String::new();
    let mut body = sse(&serde_json::json!({ "type": "message_start", "message": { "usage": {} } }));
    body += &sse(
        &serde_json::json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text" } }),
    );
    for n in 0..PIECES {
        let piece = format!("w{n} \u{65e5}\u{1f600} ");
        body += &sse(
            &serde_json::json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": piece } }),
        );
        said += &piece;
    }
    body += &sse(&serde_json::json!({ "type": "content_block_stop", "index": 0 }));
    body += &sse(
        &serde_json::json!({ "type": "content_block_start", "index": 1, "content_block": { "type": "tool_use", "id": "t", "name": "write" } }),
    );
    let part = |text: &str| {
        sse(
            &serde_json::json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "input_json_delta", "partial_json": text } }),
        )
    };
    body += &part("{\"content\":\"");
    for _ in 0..PIECES {
        body += &part("some code ");
    }
    body += &part("\"}");
    body += &sse(&serde_json::json!({ "type": "content_block_stop", "index": 1 }));
    body += &sse(&serde_json::json!({ "type": "message_stop" }));
    (body, said)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_fast_reply_arrives_whole() {
    let (body, said) = reply();
    let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut to, _) = server.accept().await.unwrap();
        let _ = to.read(&mut [0_u8; 65_536]).await;
        let head =
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
        to.write_all(head.as_bytes()).await.unwrap();
        // An odd size, so that characters are cut.
        for packet in body.as_bytes().chunks(1_367) {
            to.write_all(packet).await.unwrap();
        }
    });
    let (events, mut heard) = Events::to_one();
    let options = AnthropicOptions {
        api_key: Some("test".into()),
        ..AnthropicOptions::default()
    };
    let started = Instant::now();
    tokio::spawn(stream(
        events,
        "s".into(),
        "m".into(),
        "anthropic".into(),
        Some(address),
        Context::default(),
        options,
    ));
    let mut got = String::new();
    while let Some((_, token)) = heard.recv().await {
        got += token["delta"].as_str().unwrap_or_default();
        if token["done"] == true {
            assert!(
                token["message"]["errorMessage"].is_null(),
                "{}",
                token["message"]["errorMessage"]
            );
            break;
        }
    }
    let took = started.elapsed();
    println!(
        "{} pieces in {took:?}: {:.0} a second",
        2 * PIECES,
        (2 * PIECES) as f64 / took.as_secs_f64()
    );
    println!(
        "whole: {} ({} of {} bytes)",
        got == said,
        got.len(),
        said.len()
    );
    assert!(got == said, "the reply is not what was sent");
}
