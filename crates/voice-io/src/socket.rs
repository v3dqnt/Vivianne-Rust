//! One WebSocket to a voice service. Text frames in, text frames out; closing the sender closes the socket.

use std::time::Duration;

use futures::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::sync::mpsc;
use tokio_websockets::{ClientBuilder, Connector, Message};

/// An open connection: send events with `send`, read the service's events from `heard`.
#[derive(Debug)]
pub struct Link {
    pub send: mpsc::Sender<Value>,
    pub heard: mpsc::Receiver<String>,
}

/// Connect with `Authorization: Bearer <key>`. The key is never logged or put in an error.
pub async fn open(url: &str, bearer: &str) -> Result<Link, String> {
    let uri: http::Uri = url.parse().map_err(|_| "bad address".to_owned())?;
    // Already installed (by this or another crate) is fine: any process-wide default will do.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let connector = Connector::new().map_err(|_| "no secure connection available".to_owned())?;
    let value = http::HeaderValue::from_str(&format!("Bearer {bearer}"))
        .map_err(|_| "the key is not a valid header".to_owned())?;
    let builder = ClientBuilder::from_uri(uri.clone())
        .add_header(http::header::AUTHORIZATION, value)
        .map_err(|_| "bad header".to_owned())?;
    let host = uri.host().ok_or("bad address")?.to_owned();
    let secure = uri.scheme_str() == Some("wss");
    let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
    let connect = async {
        let stream = tokio::net::TcpStream::connect((host.as_str(), port)).await?;
        // Speech goes out in many small messages: each leaves at once instead of waiting to be joined to the next.
        stream.set_nodelay(true)?;
        let stream = if secure {
            connector.wrap(&host, stream).await?
        } else {
            Connector::Plain.wrap(&host, stream).await?
        };
        builder.connect_on(stream).await
    };
    let (mut ws, _) = tokio::time::timeout(Duration::from_secs(15), connect)
        .await
        .map_err(|_| "timed out".to_owned())?
        .map_err(|e| {
            format!(
                "could not connect: {}",
                e.to_string().replace(bearer, "<key>")
            )
        })?;
    let (send, mut commands) = mpsc::channel::<Value>(64);
    let (out, heard) = mpsc::channel::<String>(256);
    tokio::spawn(async move {
        loop {
            tokio::select! {
                command = commands.recv() => {
                    let Some(event) = command else {
                        let _ = ws.close().await;
                        break;
                    };
                    if ws.send(Message::text(event.to_string())).await.is_err() {
                        break;
                    }
                },
                frame = ws.next() => match frame {
                    Some(Ok(message)) if message.is_text() => {
                        let text = message.as_text().unwrap_or_default().to_owned();
                        if out.send(text).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(message)) if message.is_close() => break,
                    Some(Ok(_)) => {}
                    Some(Err(_)) | None => break,
                },
            }
        }
    });
    Ok(Link { send, heard })
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::{SinkExt, StreamExt};
    use serde_json::json;
    use std::time::Duration;
    use tokio::net::TcpListener;
    use tokio_websockets::{Message, ServerBuilder};

    async fn listener() -> (TcpListener, String) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let url = format!("ws://{}", listener.local_addr().expect("addr"));
        (listener, url)
    }

    #[tokio::test]
    async fn it_sends_the_bearer_passes_events_out_and_text_back() {
        let (listener, url) = listener().await;
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accept");
            let (request, mut ws) = ServerBuilder::new()
                .accept(stream)
                .await
                .expect("handshake");
            let auth = request
                .headers()
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let got = ws.next().await.expect("a frame").expect("ok");
            ws.send(Message::text(format!(
                "{{\"echo\":{}}}",
                got.as_text().expect("text")
            )))
            .await
            .expect("reply");
            auth
        });
        let mut link = open(&url, "sekret").await.expect("opens");
        link.send
            .send(json!({"type": "ping"}))
            .await
            .expect("sends");
        let back = tokio::time::timeout(Duration::from_secs(5), link.heard.recv())
            .await
            .expect("in time")
            .expect("a reply");
        assert_eq!(back, r#"{"echo":{"type":"ping"}}"#);
        assert_eq!(
            server.await.expect("server").as_deref(),
            Some("Bearer sekret")
        );
    }

    #[tokio::test]
    async fn dropping_the_sender_closes_the_socket_and_the_server_going_away_ends_heard() {
        let (listener, url) = listener().await;
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accept");
            let (_, mut ws) = ServerBuilder::new()
                .accept(stream)
                .await
                .expect("handshake");
            // The client closing ends the stream.
            while let Some(Ok(m)) = ws.next().await {
                if m.is_close() {
                    break;
                }
            }
        });
        let Link { send, mut heard } = open(&url, "k").await.expect("opens");
        drop(send);
        tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .expect("the server saw the close")
            .expect("server");
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(5), heard.recv())
                .await
                .expect("in time"),
            None
        );
    }

    #[tokio::test]
    async fn a_bad_address_or_nothing_listening_is_an_error_that_does_not_show_the_key() {
        let bad = open("not a url", "sekret").await.expect_err("bad address");
        assert!(!bad.contains("sekret"));
        let (listener, url) = listener().await;
        drop(listener);
        let refused = open(&url, "sekret").await.expect_err("refused");
        assert!(!refused.contains("sekret"));
    }
}
