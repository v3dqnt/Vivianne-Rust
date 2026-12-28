//! Checks, against a real project with migration 18 applied, who may join a person's wake channel and that no client
//! may send on it. It signs tokens for a made-up user with the hub's key and never prints the key or a token.
//!
//! `$env:HUB_REALTIME_KEY = Get-Content <key file> -Raw` (PowerShell), then
//! `cargo run -p vivianne-hub-client --example wake_probe -- <https://ref.supabase.co> <publishable key>`

use std::time::Duration;

use futures::{SinkExt as _, StreamExt as _};
use serde_json::json;
use tokio_websockets::{ClientBuilder, MaybeTlsStream, Message, WebSocketStream};
use vivianne_hub::realtime::Minter;

type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// The next frame holding `word`, if one comes within `seconds`.
async fn frame(socket: &mut Socket, word: &str, seconds: u64) -> Option<String> {
    let wait = async {
        while let Some(Ok(message)) = socket.next().await {
            if let Some(text) = message.as_text()
                && text.contains(word)
            {
                return Some(text.chars().take(300).collect());
            }
        }
        None
    };
    tokio::time::timeout(Duration::from_secs(seconds), wait)
        .await
        .ok()
        .flatten()
}

/// Joins `channel` privately and says what the server answered.
async fn join(
    address: &str,
    token: &str,
    channel: &str,
) -> Result<(Socket, Option<String>), String> {
    let (mut socket, _) = ClientBuilder::new()
        .uri(address)
        .map_err(|_| "that address is not one")?
        .connect()
        .await
        .map_err(|_| "could not connect")?;
    let config = json!({ "broadcast": { "ack": false, "self": true }, "private": true });
    let join = json!(["1", "1", format!("realtime:{channel}"), "phx_join",
        { "config": config, "access_token": token }]);
    socket
        .send(Message::text(join.to_string()))
        .await
        .map_err(|_| "could not send")?;
    let answer = frame(&mut socket, "phx_reply", 10).await;
    Ok((socket, answer))
}

#[tokio::main]
async fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (Some(supabase), Some(key)) = (args.next(), args.next()) else {
        return Err("usage: wake_probe <https://ref.supabase.co> <publishable key>".into());
    };
    let private = std::env::var("HUB_REALTIME_KEY").map_err(|_| "set HUB_REALTIME_KEY first")?;
    let minter = Minter::from_jwk(&private).map_err(|e| e.to_string())?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0));
    let (token, _) = minter.mint("probe_a", now)?;
    let base = supabase.trim_end_matches('/');
    let address = format!(
        "{}/realtime/v1/websocket?apikey={key}&vsn=2.0.0",
        base.replacen("https://", "wss://", 1)
    );

    let (mut own, answer) = join(&address, &token, "person:probe_a").await?;
    println!("1. Own channel (want status ok): {answer:?}");
    let (_, other) = join(&address, &token, "person:probe_b").await?;
    println!("2. Another person's (want status error): {other:?}");

    reqwest::Client::new()
        .post(format!("{base}/realtime/v1/api/broadcast"))
        .header("apikey", &key)
        .header("authorization", format!("Bearer {token}"))
        .json(&json!({ "messages": [
            { "topic": "person:probe_a", "event": "probe-send", "payload": {}, "private": true }
        ]}))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let heard = frame(&mut own, "probe-send", 5).await;
    println!("3. A send by a client (want None, nothing arrives): {heard:?}");
    Ok(())
}
