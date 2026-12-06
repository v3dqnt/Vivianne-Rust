//! `viv acp` with a project's memory on: a prompt is noted, and the note comes back with a later one. The test runs
//! in a process of its own with a temporary `VIV_HOME`.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::pedantic)] // tests assert by panicking

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use vivianne_core::context::ContextSource;
use vivianne_providers::{ChatEvent, ChatRequest, EventStream, Provider, ProviderError};
use vivianne_remote::acp::{Built, Host, Threads, serve};
use vivianne_remote::memory::ProjectMemory;
use vivianne_runtime::Agent;
use vivianne_runtime::store::SavedThread;
use vivianne_tools::Toolbox;

#[path = "../../host/tests/support/home.rs"]
mod home;

#[derive(Default)]
struct Recording(Mutex<Vec<ChatRequest>>);

#[async_trait]
impl Provider for Recording {
    fn id(&self) -> &'static str {
        "scripted"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        self.0.lock().unwrap().push(request.clone());
        let reply = [
            ChatEvent::Text("We tag, then the pipeline publishes.".to_owned()),
            ChatEvent::Done,
        ];
        Ok(Box::pin(futures::stream::iter(reply.into_iter().map(Ok))))
    }
}

struct Nowhere;

impl Threads for Nowhere {
    fn save(&self, _: &SavedThread) -> Result<(), String> {
        Ok(())
    }
    fn load(&self, _: &str) -> Option<SavedThread> {
        None
    }
    fn list(&self, _: Option<&str>) -> Vec<(String, String)> {
        Vec::new()
    }
    fn lease(&self, _: &str) -> Result<Box<dyn Send>, String> {
        Ok(Box::new(()))
    }
}

#[test]
fn a_prompt_over_acp_is_noted_and_comes_back_with_the_next() {
    if !home::in_own_home() {
        return;
    }
    tokio::runtime::Runtime::new().unwrap().block_on(talk());
}

async fn talk() {
    let project = std::path::PathBuf::from(std::env::var_os("VIV_HOME").unwrap()).join("project");
    std::fs::create_dir_all(&project).unwrap();
    let root = project.display().to_string();
    vivianne_memory::enable(&root).await.unwrap();

    let provider = Arc::new(Recording::default());
    let model = provider.clone();
    let host = Host {
        build: Arc::new(move |dir: &Path| {
            let memory = ProjectMemory::new(dir, "scripted", "m");
            let mut tools = Toolbox::coding(dir);
            memory.equip(&mut tools);
            Ok(Built {
                agent: memory.attach(Agent::new(model.clone(), "m", None, tools)),
                provider: "scripted".to_owned(),
                model: "m".to_owned(),
            })
        }),
        threads: Arc::new(Nowhere),
    };
    let (mut to, server_in) = tokio::io::duplex(1 << 16);
    let (server_out, from) = tokio::io::duplex(1 << 16);
    tokio::spawn(serve(host, BufReader::new(server_in), server_out));
    let mut from = BufReader::new(from);

    let mut next = 0;
    macro_rules! ask {
        ($method:expr, $params:expr) => {{
            next += 1;
            let line = format!("{}\n", json!({"jsonrpc": "2.0", "id": next, "method": $method, "params": $params}));
            to.write_all(line.as_bytes()).await.unwrap();
            loop {
                let mut line = String::new();
                tokio::time::timeout(Duration::from_secs(20), from.read_line(&mut line)).await.unwrap().unwrap();
                let message: Value = serde_json::from_str(&line).unwrap();
                if message["id"] == next && message.get("method").is_none() {
                    break message;
                }
            }
        }};
    }

    ask!("initialize", json!({"protocolVersion": 1}));
    let session =
        ask!("session/new", json!({"cwd": root, "mcpServers": []}))["result"]["sessionId"].clone();
    ask!(
        "session/prompt",
        json!({"sessionId": session, "prompt": [{"type": "text", "text": "how do we release?"}]})
    );
    let session =
        ask!("session/new", json!({"cwd": root, "mcpServers": []}))["result"]["sessionId"].clone();
    ask!(
        "session/prompt",
        json!({"sessionId": session, "prompt": [{"type": "text", "text": "release the new version"}]})
    );

    let notes = vivianne_memory::store::recent_by_kind(&root, "auto", 9)
        .await
        .unwrap();
    assert!(
        notes.iter().any(|n| n
            .text
            .starts_with("Asked: how do we release?. Result: We tag")),
        "{notes:?}"
    );
    let sent = provider.0.lock().unwrap();
    let last = sent.last().unwrap();
    assert!(
        last.messages
            .iter()
            .any(|m| m.context == Some(ContextSource::Memory)
                && m.text.contains("how do we release?"))
    );
    assert!(
        last.tools.iter().any(|t| t.name == "recall")
            && last.tools.iter().any(|t| t.name == "remember")
    );
}
