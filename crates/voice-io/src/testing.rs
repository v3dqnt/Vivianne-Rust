//! A stand-in for a voice service, for the sessions' tests.

use futures::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_websockets::{Message, ServerBuilder};

pub async fn serve() -> (
    String,
    tokio::task::JoinHandle<Vec<Value>>,
    mpsc::Sender<Value>,
) {
    // A fake service: it records every event it gets and sends whatever the test pushes.
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let url = format!("ws://{}", listener.local_addr().expect("addr"));
    let (push, mut pushed) = mpsc::channel::<Value>(64);
    let task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept");
        let (_, mut ws) = ServerBuilder::new()
            .accept(stream)
            .await
            .expect("handshake");
        let mut got = Vec::new();
        loop {
            tokio::select! {
                frame = ws.next() => match frame {
                    Some(Ok(m)) if m.is_text() => {
                        got.push(serde_json::from_str(m.as_text().unwrap_or("{}")).unwrap_or(Value::Null));
                    }
                    Some(Ok(m)) if m.is_close() => break,
                    Some(Ok(_)) => {}
                    _ => break,
                },
                event = pushed.recv() => {
                    if let Some(event) = event {
                        let _ = ws.send(Message::text(event.to_string())).await;
                    }
                },
            }
        }
        got
    });
    (url, task, push)
}

pub fn kinds(events: &[Value]) -> Vec<String> {
    events
        .iter()
        .map(|e| e["type"].as_str().unwrap_or("?").to_owned())
        .collect()
}
