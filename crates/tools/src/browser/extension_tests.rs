use tokio_tungstenite::tungstenite::client::IntoClientRequest;

use super::*;

const SECRET: &str = "00112233";

async fn connect(origin: &str) -> Option<tokio_tungstenite::WebSocketStream<TcpStream>> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let at = listener.local_addr().unwrap();
    tokio::spawn(accept(listener, SECRET.to_owned()));
    let mut request = format!("ws://{at}/vivianne").into_client_request().unwrap();
    request
        .headers_mut()
        .insert("origin", origin.parse().unwrap());
    let stream = TcpStream::connect(at).await.unwrap();
    tokio_tungstenite::client_async(request, stream)
        .await
        .ok()
        .map(|(socket, _)| socket)
}

async fn hear(socket: &mut Socket) -> Option<Value> {
    match socket.next().await?.ok()? {
        Message::Text(text) => serde_json::from_str(&text).ok(),
        _ => None,
    }
}

async fn say_hello(socket: &mut Socket, secret: &str, browser: &str) -> Option<Value> {
    let challenge = hear(socket).await?;
    let said = format!("extension:{}", challenge["nonce"].as_str()?);
    let proof = hex(&mac(secret, &said)?.finalize().into_bytes());
    send(
        socket,
        json!({ "type": "hello", "proof": proof, "nonce": "abc", "browser": browser }),
    )
    .await?;
    hear(socket).await
}

#[tokio::test]
async fn a_page_or_a_program_without_the_secret_is_turned_away() {
    assert!(connect("https://evil.example").await.is_none());
    let mut socket = connect(ORIGIN).await.unwrap();
    assert!(say_hello(&mut socket, "wrong", "Impostor").await.is_none());
    assert!(pick("impostor").is_none());
}

#[tokio::test]
async fn the_extension_is_answered_with_the_apps_own_proof_and_then_asked() {
    let mut socket = connect(ORIGIN).await.unwrap();
    let ready = say_hello(&mut socket, SECRET, "Testbrowser").await.unwrap();
    assert!(proven(SECRET, "app:abc", ready["proof"].as_str().unwrap()));

    let ask = loop {
        if let Some((_, ask)) = pick("testbrowser") {
            break ask;
        }
        tokio::task::yield_now().await;
    };
    let (reply, answer) = oneshot::channel();
    ask.send(Asked {
        method: "get_url".into(),
        params: json!({}),
        reply,
    })
    .unwrap();
    let asked = loop {
        let said = hear(&mut socket).await.unwrap();
        if said["id"].is_u64() {
            break said;
        }
    };
    assert_eq!(asked["method"], "get_url");
    send(
        &mut socket,
        json!({ "id": asked["id"], "result": { "text": "https://a.test" } }),
    )
    .await
    .unwrap();
    assert_eq!(
        readable(&answer.await.unwrap().unwrap()).unwrap(),
        "https://a.test"
    );
}

#[test]
fn the_persons_steps_are_handed_over() {
    let why = readable(&json!({ "needsPerson": "payment", "host": "shop.test" })).unwrap_err();
    assert!(why.contains("shop.test") && why.contains("`ask`"));
}

#[test]
fn the_files_are_written_and_the_secret_is_kept() {
    let folder = std::env::temp_dir().join(format!("viv-ext-{}", std::process::id()));
    let first = write_files(&folder).unwrap();
    assert_eq!(first.len(), 64);
    assert_eq!(write_files(&folder).unwrap(), first);
    assert!(folder.join("page.js").is_file());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn every_tool_is_one_the_browser_server_offers() {
    for tool in tools() {
        let name = tool.name.strip_prefix("agent_browser_").unwrap();
        assert!(super::super::OFFERED.contains(&name), "{name}");
    }
}

#[tokio::test]
async fn it_registers_as_the_browser_server() {
    let named: Vec<String> = crate::mcp::add_server(config())
        .await
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect();
    crate::mcp::remove_server(super::super::SERVER).await;
    assert_eq!(named.len(), tools().len());
    assert!(named.iter().any(|n| n == "agent_browser_open"));
}
