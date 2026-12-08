//! The driver: one WebSocket to the project's Realtime server, run by the pure [`Session`]. It owns the socket, the
//! clock and the token source; every decision about what to send or when to reconnect is the session's.

use std::collections::VecDeque;
use std::time::Duration;

use async_trait::async_trait;
use futures::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio::time::{Instant, interval, sleep};
use tokio_websockets::{ClientBuilder, Connector, Message};

use crate::session::{Event, Input, Output, Session, Status};

/// How often the clock is read; the session decides what a tick means.
const TICK: Duration = Duration::from_secs(2);

/// Where the person's Supabase sign-in token comes from. The hub signs it (`POST /v1/realtime-token`, kept fresh by
/// `vivianne_hub_client::realtime::RealtimeTokens`), and the host supplies it through this.
#[async_trait]
pub trait Tokens: Send + Sync {
    /// A token and the time it ends, in milliseconds since the Unix epoch.
    async fn token(&self) -> Result<(String, u64), String>;
}

#[derive(Debug, Clone)]
pub struct Config {
    /// The full `wss://` address.
    pub url: String,
    /// `project:<id>`.
    pub channel: String,
    /// This agent's key in presence.
    pub presence_key: String,
}

/// The realtime address of a project: `https://<ref>.supabase.co` and the publishable key.
#[must_use]
pub fn socket_url(base: &str, key: &str) -> String {
    let host = base.trim_end_matches('/');
    let host = host.strip_prefix("https://").map_or_else(
        || host.replacen("http://", "ws://", 1),
        |h| format!("wss://{h}"),
    );
    format!("{host}/realtime/v1/websocket?apikey={key}&vsn=2.0.0")
}

/// What the rest of the app hears.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Status(Status),
    Event(Event),
}

/// Runs until [`Input::Stop`] arrives or `commands` closes. The link reconnects by itself; only the status says how it
/// is doing.
pub async fn run(
    config: Config,
    tokens: &dyn Tokens,
    mut commands: mpsc::Receiver<Input>,
    heard: mpsc::Sender<Heard>,
) {
    let began = Instant::now();
    let now = || u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
    let mut session = Session::new(&config.channel, &config.presence_key);
    let mut pending: VecDeque<Output> = session.start(now()).into();
    let mut socket: Option<Socket> = None;
    let mut wake = interval(TICK);
    let mut stopped = false;
    loop {
        // Do what the session said, which may itself produce more to do.
        while let Some(output) = pending.pop_front() {
            match output {
                Output::Status(status) => {
                    stopped |= status == Status::Stopped;
                    let _ = heard.send(Heard::Status(status)).await;
                }
                Output::Deliver(event) => {
                    let _ = heard.send(Heard::Event(event)).await;
                }
                Output::Send(text) => {
                    if let Some(ws) = socket.as_mut()
                        && ws.send(Message::text(text)).await.is_err()
                    {
                        pending.extend(session.step(now(), Input::Closed));
                    }
                }
                Output::Close => {
                    if let Some(mut ws) = socket.take() {
                        let _ = ws.close().await;
                    }
                }
                Output::NeedToken => {
                    let input = match tokens.token().await {
                        Ok((jwt, expires_at)) => Input::Token { jwt, expires_at },
                        Err(_) => Input::TokenFailed,
                    };
                    pending.extend(session.step(now(), input));
                }
                Output::Connect { after_ms } => {
                    let mut aborted = false;
                    if after_ms > 0 {
                        // A command during the wait still counts, above all Stop.
                        let deadline = sleep(Duration::from_millis(after_ms));
                        tokio::pin!(deadline);
                        loop {
                            tokio::select! {
                                () = &mut deadline => break,
                                command = commands.recv() => {
                                    let stop = matches!(command, Some(Input::Stop) | None);
                                    let out = session.step(now(), command.unwrap_or(Input::Stop));
                                    if stop { pending.extend(out); aborted = true; break; }
                                }
                            }
                        }
                    }
                    if aborted {
                        continue;
                    }
                    match connect(&config.url).await {
                        Ok(ws) => {
                            socket = Some(ws);
                            pending.extend(session.step(now(), Input::Opened));
                        }
                        Err(_) => pending.extend(session.step(now(), Input::Closed)),
                    }
                }
            }
        }
        if stopped {
            return;
        }
        let next = async {
            match socket.as_mut() {
                Some(ws) => ws.next().await,
                None => futures::future::pending().await,
            }
        };
        tokio::select! {
            incoming = next => match incoming {
                Some(Ok(message)) if message.is_text() => {
                    if let Some(text) = message.as_text() {
                        pending.extend(session.step(now(), Input::Text(text.to_owned())));
                    }
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => { socket = None; pending.extend(session.step(now(), Input::Closed)); }
            },
            command = commands.recv() => {
                pending.extend(session.step(now(), command.unwrap_or(Input::Stop)));
            }
            _ = wake.tick() => pending.extend(session.step(now(), Input::Tick)),
        }
    }
}

type Socket =
    tokio_websockets::WebSocketStream<tokio_websockets::MaybeTlsStream<tokio::net::TcpStream>>;

async fn connect(url: &str) -> Result<Socket, String> {
    let uri: http::Uri = url.parse().map_err(|_| "bad address".to_owned())?;
    // Already installed (by this or another crate) is fine: any process-wide default will do.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let connector = Connector::new().map_err(|e| e.to_string())?;
    let (ws, _) = tokio::time::timeout(
        Duration::from_secs(15),
        ClientBuilder::from_uri(uri).connector(&connector).connect(),
    )
    .await
    .map_err(|_| "timed out".to_owned())?
    .map_err(|e| e.to_string())?;
    Ok(ws)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tokio::net::TcpListener;
    use tokio_websockets::ServerBuilder;

    struct Fixed;

    #[async_trait]
    impl Tokens for Fixed {
        async fn token(&self) -> Result<(String, u64), String> {
            Ok(("tok".into(), u64::MAX / 2))
        }
    }

    #[test]
    fn the_address_is_secure_unless_the_project_is_local() {
        assert_eq!(
            socket_url("https://abc.supabase.co/", "K"),
            "wss://abc.supabase.co/realtime/v1/websocket?apikey=K&vsn=2.0.0"
        );
        assert_eq!(
            socket_url("http://127.0.0.1:54321", "K"),
            "ws://127.0.0.1:54321/realtime/v1/websocket?apikey=K&vsn=2.0.0"
        );
    }

    /// A local server that joins whoever connects, sends one broadcast, then waits for what the client sends.
    #[tokio::test]
    async fn it_joins_hears_a_broadcast_and_sends_one_back() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (_, mut ws) = ServerBuilder::new().accept(stream).await.unwrap();
            let join = crate::phoenix::parse(ws.next().await.unwrap().unwrap().as_text().unwrap())
                .unwrap();
            assert_eq!(
                (join.event.as_str(), join.payload["access_token"].as_str()),
                ("phx_join", Some("tok"))
            );
            let r = join.reference.clone().unwrap();
            ws.send(Message::text(
                json!([r, r, join.topic, "phx_reply", {"status": "ok", "response": {}}])
                    .to_string(),
            ))
            .await
            .unwrap();
            ws.send(Message::text(
                json!([r, null, join.topic, "broadcast", {"event": "ask", "payload": {"q": 1}}])
                    .to_string(),
            ))
            .await
            .unwrap();
            let back = crate::phoenix::parse(ws.next().await.unwrap().unwrap().as_text().unwrap())
                .unwrap();
            (
                back.event,
                back.payload["event"].as_str().map(str::to_owned),
            )
        });
        let (commands, input) = mpsc::channel(8);
        let (out, mut heard) = mpsc::channel(32);
        let config = Config {
            url,
            channel: "project:p1".into(),
            presence_key: "agent-1".into(),
        };
        let driver = tokio::spawn(async move { run(config, &Fixed, input, out).await });
        let mut seen = Vec::new();
        while let Some(h) = tokio::time::timeout(Duration::from_secs(10), heard.recv())
            .await
            .unwrap()
        {
            let done = matches!(h, Heard::Event(Event::Broadcast { .. }));
            seen.push(h);
            if done {
                break;
            }
        }
        assert!(seen.contains(&Heard::Status(Status::Joined)));
        assert!(seen.contains(&Heard::Event(Event::Broadcast {
            event: "ask".into(),
            payload: json!({"q": 1})
        })));
        commands
            .send(Input::Broadcast {
                event: "answer".into(),
                payload: json!({"yes": true}),
            })
            .await
            .unwrap();
        assert_eq!(
            server.await.unwrap(),
            ("broadcast".to_owned(), Some("answer".to_owned()))
        );
        commands.send(Input::Stop).await.unwrap();
        tokio::time::timeout(Duration::from_secs(10), driver)
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn a_server_that_is_not_there_means_retrying_not_giving_up_and_stop_still_works() {
        let (commands, input) = mpsc::channel(8);
        let (out, mut heard) = mpsc::channel(32);
        let config = Config {
            url: "ws://127.0.0.1:1".into(),
            channel: "project:p1".into(),
            presence_key: "k".into(),
        };
        let driver = tokio::spawn(async move { run(config, &Fixed, input, out).await });
        let retrying = loop {
            if let Heard::Status(Status::Retrying { in_ms, .. }) =
                tokio::time::timeout(Duration::from_secs(10), heard.recv())
                    .await
                    .unwrap()
                    .unwrap()
            {
                break in_ms;
            }
        };
        assert_eq!(retrying, 1_000);
        commands.send(Input::Stop).await.unwrap();
        tokio::time::timeout(Duration::from_secs(10), driver)
            .await
            .unwrap()
            .unwrap();
    }
}
