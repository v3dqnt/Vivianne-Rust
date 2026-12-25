use super::*;
use crate::wire::code;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;

/// Answers every run with one line of text, then done.
pub(super) struct Echo;

impl Runner for Echo {
    fn start(
        &self,
        spec: RunSpec,
        events: mpsc::UnboundedSender<SessionEvent>,
        _cancel: CancellationToken,
    ) -> Result<(), String> {
        let _ = events.send(SessionEvent::Text {
            text: format!("echo {}", spec.prompt),
        });
        let _ = events.send(SessionEvent::ApprovalRefused {
            title: "write".into(),
        });
        let _ = events.send(SessionEvent::Done);
        Ok(())
    }
}

pub(super) fn temp_home(tag: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("viv-app-server-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    home
}

pub(super) type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

pub(super) async fn open(addr: SocketAddr) -> Ws {
    tokio_tungstenite::connect_async(format!("ws://{addr}"))
        .await
        .unwrap()
        .0
}

pub(super) async fn rpc(ws: &mut Ws, id: u64, method: &str, params: Value) -> Value {
    ws.send(Message::text(
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }).to_string(),
    ))
    .await
    .unwrap();
    loop {
        let Some(Ok(Message::Text(t))) = ws.next().await else {
            panic!("closed")
        };
        let v: Value = serde_json::from_str(&t).unwrap();
        if v["id"] == id {
            return v;
        }
    }
}

fn hello_params(token: Option<&str>) -> Value {
    json!({
        "api_version": API_VERSION,
        "manifest": { "id": "notes", "name": "Notes", "version": "1", "capabilities": ["agent_sessions", "network", "model_routing"] },
        "token": token,
    })
}

#[tokio::test]
async fn an_app_pairs_waits_for_approval_then_runs_a_session_and_the_kill_switch_ends_it() {
    let home = temp_home("flow");
    let project = home.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let bound = bind(&home, Arc::new(Echo), 0).await.unwrap();
    let addr = bound.addr();
    assert!(
        std::fs::read_to_string(endpoint_path(&home))
            .unwrap()
            .contains(&addr.port().to_string())
    );
    let stop = CancellationToken::new();
    tokio::spawn(bound.run(stop.clone()));

    let mut ws = open(addr).await;
    assert_eq!(
        rpc(&mut ws, 1, "session.start", json!({})).await["error"]["code"],
        code::UNAUTHORIZED
    );
    let first = rpc(&mut ws, 2, "hello", hello_params(None)).await;
    assert_eq!(first["result"]["status"], "pending");
    let token = first["result"]["token"].as_str().unwrap().to_owned();
    let start = json!({ "workspace": project, "provider": "x", "model": "y", "prompt": "hi" });
    assert_eq!(
        rpc(&mut ws, 3, "session.start", start.clone()).await["error"]["code"],
        code::PENDING
    );

    // The person approves it, with the project but without the sensitive network grant.
    let mut grants = Grants::load(&home).unwrap();
    let canonical = crate::grants::plain_path(std::fs::canonicalize(&project).unwrap())
        .display()
        .to_string();
    assert!(!canonical.starts_with(r"\\?\"));
    grants
        .approve(
            "notes",
            &[crate::Capability::ModelRouting],
            &[canonical],
            Some(&crate::grants::code_of(&grants, "notes")),
        )
        .unwrap();
    grants.save(&home).unwrap();

    // A stranger with the same id and no token is refused.
    let mut other = open(addr).await;
    assert_eq!(
        rpc(&mut other, 1, "hello", hello_params(None)).await["error"]["code"],
        code::UNAUTHORIZED
    );

    let mut ws = open(addr).await;
    let again = rpc(&mut ws, 1, "hello", hello_params(Some(&token))).await;
    assert_eq!(again["result"]["status"], "approved");
    assert!(again["result"]["token"].is_null());
    assert_eq!(again["result"]["not_granted"], json!(["network"]));
    let elsewhere = json!({ "workspace": home, "provider": "x", "model": "y", "prompt": "hi" });
    assert_eq!(
        rpc(&mut ws, 2, "session.start", elsewhere).await["error"]["code"],
        code::WORKSPACE
    );
    let started = rpc(&mut ws, 3, "session.start", start).await;
    let sid = started["result"]["session_id"].as_str().unwrap().to_owned();
    let mut seen = Vec::new();
    while seen.last().map(String::as_str) != Some("done") {
        let Some(Ok(Message::Text(t))) = ws.next().await else {
            panic!("closed")
        };
        let v: Value = serde_json::from_str(&t).unwrap();
        assert_eq!(v["params"]["session_id"], sid.as_str());
        seen.push(v["params"]["event"]["type"].as_str().unwrap().to_owned());
    }
    assert_eq!(seen, ["text", "approval_refused", "done"]);
    let audit = std::fs::read_to_string(home.join("apps/audit.jsonl")).unwrap();
    assert!(audit.contains(r#""what":"tool:write","outcome":"refused""#));
    assert!(!audit.contains(&token));

    // The kill switch: the connection is closed and later calls are refused.
    let mut grants = Grants::load(&home).unwrap();
    grants.disable("notes").unwrap();
    grants.save(&home).unwrap();
    let closed = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            match ws.next().await {
                None | Some(Err(_) | Ok(Message::Close(_))) => break,
                _ => {}
            }
        }
    })
    .await;
    assert!(closed.is_ok());
    stop.cancel();
    let _ = std::fs::remove_dir_all(&home);
}

#[tokio::test]
async fn a_browser_page_cannot_connect() {
    let home = temp_home("origin");
    let bound = bind(&home, Arc::new(Echo), 0).await.unwrap();
    let addr = bound.addr();
    let stop = CancellationToken::new();
    tokio::spawn(bound.run(stop.clone()));
    let mut req = format!("ws://{addr}").into_client_request().unwrap();
    req.headers_mut()
        .insert("origin", "https://example.com".parse().unwrap());
    assert!(tokio_tungstenite::connect_async(req).await.is_err());
    let mut req = format!("ws://{addr}").into_client_request().unwrap();
    req.headers_mut()
        .insert("host", "evil.example:80".parse().unwrap());
    assert!(tokio_tungstenite::connect_async(req).await.is_err());
    stop.cancel();
    let _ = std::fs::remove_dir_all(&home);
}

#[tokio::test]
async fn an_app_saying_hello_again_never_undoes_the_kill_switch() {
    let home = temp_home("race");
    let bound = bind(&home, Arc::new(Echo), 0).await.unwrap();
    let addr = bound.addr();
    let stop = CancellationToken::new();
    tokio::spawn(bound.run(stop.clone()));
    let mut ws = open(addr).await;
    let token = rpc(&mut ws, 1, "hello", hello_params(None)).await["result"]["token"]
        .as_str()
        .unwrap()
        .to_owned();
    Grants::update(&home, |g| {
        g.approve("notes", &[], &[], Some(&crate::grants::code_of(g, "notes")))
            .map(|()| ((), true))
    })
    .unwrap();
    Grants::update(&home, |g| g.disable("notes").map(|()| ((), true))).unwrap();
    // A reconnecting app keeps saying hello; the app stays switched off.
    for n in 0..5 {
        let mut ws = open(addr).await;
        let answer = rpc(&mut ws, n, "hello", hello_params(Some(&token))).await;
        assert_eq!(answer["result"]["status"], "disabled");
    }
    assert_eq!(
        Grants::load(&home).unwrap().status("notes"),
        Some(Status::Disabled)
    );
    stop.cancel();
    let _ = std::fs::remove_dir_all(&home);
}
