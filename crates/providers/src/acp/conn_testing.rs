//! Tests for `conn.rs`.

//! An agent that runs inside the test process, writing and reading the same frames a real one does.

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};

use super::*;

/// The agent's end of the two pipes.
pub struct Peer {
    out: DuplexStream,
    inp: BufReader<DuplexStream>,
}

/// What the agent would have answered to `initialize`.
pub fn greeted(conn: &Conn, version: u64, caps: Value) {
    conn.version.store(version, Ordering::SeqCst);
    let _ = conn.caps.set(caps);
}

/// A connection to an in-process agent.
pub fn peer(name: &str) -> (Arc<Conn>, Peer) {
    let (to_agent, from_vivianne) = tokio::io::duplex(1 << 16);
    let (to_vivianne, from_agent) = tokio::io::duplex(1 << 16);
    let conn = wire(
        Box::new(to_agent),
        Box::new(BufReader::new(from_agent)),
        None,
        TreeKillOnDrop { pid: None },
        name.to_owned(),
    );
    (
        conn,
        Peer {
            out: to_vivianne,
            inp: BufReader::new(from_vivianne),
        },
    )
}

impl Peer {
    /// The next message Vivianne sends. Panics rather than hang the suite.
    pub async fn recv(&mut self) -> Value {
        let mut line = String::new();
        let read =
            tokio::time::timeout(Duration::from_secs(10), self.inp.read_line(&mut line)).await;
        assert!(matches!(read, Ok(Ok(n)) if n > 0), "Vivianne sent nothing");
        serde_json::from_str(&line).unwrap_or(Value::Null)
    }

    /// The next frame if Vivianne sends one within `ms`; `None` when it stays quiet.
    pub async fn next_within(&mut self, ms: u64) -> Option<Value> {
        let mut line = String::new();
        match tokio::time::timeout(Duration::from_millis(ms), self.inp.read_line(&mut line)).await {
            Ok(Ok(n)) if n > 0 => serde_json::from_str(&line).ok(),
            _ => None,
        }
    }

    pub async fn send(&mut self, msg: Value) {
        let mut line = serde_json::to_string(&msg).unwrap_or_default();
        line.push('\n');
        let _ = self.out.write_all(line.as_bytes()).await;
        let _ = self.out.flush().await;
    }

    pub async fn answer(&mut self, id: &Value, result: Value) {
        self.send(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
            .await;
    }

    pub async fn refuse(&mut self, id: &Value, code: i64, message: &str, data: Value) {
        self.send(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message, "data": data } })).await;
    }

    /// Answers `initialize` as an agent of `version`, in that version's own shape, and returns what
    /// Vivianne asked with.
    pub async fn hello_version(&mut self, version: u64, capabilities: Value, auth: Value) -> Value {
        let msg = self.recv().await;
        assert_eq!(
            msg["method"], "initialize",
            "expected initialize, got {msg}"
        );
        let answer = if version >= 2 {
            json!({ "protocolVersion": version, "capabilities": capabilities, "info": { "name": "mock", "version": "0.0.0" }, "authMethods": auth })
        } else {
            json!({ "protocolVersion": version, "agentCapabilities": capabilities, "authMethods": auth })
        };
        self.answer(&msg["id"], answer).await;
        msg
    }

    /// Answers `initialize` as a v2 agent that does everything Vivianne asks for.
    pub async fn hello(&mut self) -> Value {
        self.hello_version(
            2,
            json!({ "session": { "prompt": { "image": {} } } }),
            json!([]),
        )
        .await
    }

    /// Answers `session/new` and returns what Vivianne asked with.
    pub async fn open(&mut self, session: &str) -> Value {
        let msg = self.recv().await;
        assert_eq!(
            msg["method"], "session/new",
            "expected session/new, got {msg}"
        );
        self.answer(&msg["id"], json!({ "sessionId": session }))
            .await;
        msg
    }

    /// [`Peer::open`] for a session that, as a real Claude one does, offers a mode: it is already in plan.
    pub async fn open_planning(&mut self, session: &str) -> Value {
        let msg = self.recv().await;
        assert_eq!(
            msg["method"], "session/new",
            "expected session/new, got {msg}"
        );
        let modes = serde_json::json!([{ "configId": "mode", "category": "mode", "currentValue": "plan", "options": [{ "value": "plan" }] }]);
        self.answer(
            &msg["id"],
            serde_json::json!({ "sessionId": session, "configOptions": modes }),
        )
        .await;
        msg
    }

    /// The turn's `session/prompt`, left unanswered so the test can stream updates first.
    pub async fn prompt(&mut self) -> Value {
        let msg = self.recv().await;
        assert_eq!(
            msg["method"], "session/prompt",
            "expected session/prompt, got {msg}"
        );
        msg
    }

    pub async fn update(&mut self, session: &str, update: Value) {
        self.send(json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": session, "update": update } })).await;
    }
}

pub fn harness(id: &str) -> Harness {
    Harness {
        id: id.to_owned(),
        name: "Mock".to_owned(),
        description: String::new(),
        icon: None,
        available: true,
        ready: true,
        launcher: "mock".to_owned(),
        args: Vec::new(),
        env: HashMap::new(),
        package: None,
        extra: Vec::new(),
        managed: false,
        download: None,
    }
}
