//! Pictures reach the model: attached ones, ones a tool saw, and the fallback for a model that cannot see.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use base64::Engine;
use serde_json::{Value, json};
use tokio::sync::mpsc::unbounded_channel;
use vivianne_attachments::{Config, SaveImage, Store};
use vivianne_core::attachment::{AttachmentRef, MediaType};
use vivianne_core::{Message, Role, Thinking, ToolCall};
use vivianne_providers::{ChatEvent, ChatRequest, EventStream, Provider, ProviderError};
use vivianne_tools::pictures::Picture;
use vivianne_tools::{Tool, ToolResult, Toolbox};

use crate::agent::Agent;

static TURN: Mutex<()> = Mutex::new(());

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

fn png() -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(PNG)
        .expect("decodes")
}

struct Scripted {
    replies: Mutex<VecDeque<Vec<ChatEvent>>>,
    seen: Mutex<Vec<ChatRequest>>,
}

impl Scripted {
    fn new(replies: Vec<Vec<ChatEvent>>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into()),
            seen: Mutex::default(),
        })
    }
    fn requests(&self) -> Vec<ChatRequest> {
        self.seen.lock().expect("lock").clone()
    }
}

#[async_trait]
impl Provider for Scripted {
    fn id(&self) -> &'static str {
        "scripted"
    }
    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        self.seen.lock().expect("lock").push(request.clone());
        let events = self
            .replies
            .lock()
            .expect("lock")
            .pop_front()
            .unwrap_or_else(|| vec![ChatEvent::Done]);
        Ok(Box::pin(futures::stream::iter(events.into_iter().map(Ok))))
    }
}

/// A tool that looks at the screen.
struct Look;

#[async_trait]
impl Tool for Look {
    fn name(&self) -> &'static str {
        "look"
    }
    async fn execute(&self, _args: &Value, _cwd: &str) -> ToolResult {
        vivianne_tools::pictures::leave(Picture {
            media_type: "image/png".into(),
            bytes: png(),
            caption: "The screen, 1x1.".into(),
        });
        ToolResult {
            content: "looked".into(),
            is_error: false,
            details: None,
        }
    }
}

fn store() -> (Arc<Store>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("viv-att-{}", uuid::Uuid::new_v4()));
    (
        Arc::new(Store::new(&dir, Config::default()).expect("opens")),
        dir,
    )
}

fn with_picture(store: &Store) -> Message {
    let image = store
        .save_image(&SaveImage {
            data: png(),
            media_type: MediaType::Png,
            name: Some("cat.png".into()),
        })
        .expect("saved");
    Message::new(Role::User, "what is this?").with_attachments(vec![AttachmentRef::Image(image)])
}

async fn run(agent: &Agent, history: &mut Vec<Message>) {
    let (tx, _rx) = unbounded_channel();
    agent
        .run(history, &tx, Thinking::Off)
        .await
        .expect("the run ends");
}

fn agent(provider: Arc<Scripted>) -> Agent {
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Look);
    Agent::new(provider, "m", None, tools)
}

#[tokio::test]
async fn a_message_with_an_image_reaches_the_provider_as_a_picture() {
    let (store, dir) = store();
    let provider = Scripted::new(vec![vec![ChatEvent::Done]]);
    let agent = agent(provider.clone()).with_attachments(store.clone());
    let mut history = vec![with_picture(&store)];
    run(&agent, &mut history).await;
    let first = &provider.requests()[0];
    assert_eq!(first.images.len(), 1);
    assert_eq!(first.images[0].media_type, "image/png");
    assert_eq!(first.images[0].message, 0);
    assert!(first.messages[0].attachments.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
#[allow(clippy::await_holding_lock)] // TURN serialises whole turns on purpose
async fn a_picture_a_tool_saw_reaches_the_next_request() {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (store, dir) = store();
    let look = ChatEvent::ToolCall(ToolCall {
        id: "1".into(),
        name: "look".into(),
        args: json!({}),
    });
    let provider = Scripted::new(vec![vec![look, ChatEvent::Done], vec![ChatEvent::Done]]);
    let agent = agent(provider.clone()).with_attachments(store);
    let mut history = vec![Message::new(Role::User, "look at the screen")];
    run(&agent, &mut history).await;
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].images.len(), 1, "the screen reaches the model");
    assert!(
        requests[1]
            .messages
            .iter()
            .any(|m| m.text.contains("The screen, 1x1.")),
        "with its caption"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_model_that_cannot_see_gets_a_line_naming_the_file() {
    let (store, dir) = store();
    let provider = Scripted::new(vec![vec![ChatEvent::Done]]);
    let agent = agent(provider.clone())
        .with_attachments(store.clone())
        .with_vision(crate::attachments::Vision::new(|_, _| false));
    let mut history = vec![with_picture(&store)];
    run(&agent, &mut history).await;
    let first = &provider.requests()[0];
    assert!(first.images.is_empty(), "no picture goes to a blind model");
    assert!(
        first.messages[0].text.contains("Attached image `cat.png`"),
        "{}",
        first.messages[0].text
    );
    assert_eq!(
        history[0].attachments.len(),
        1,
        "the thread keeps its reference"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_old_saved_message_still_loads_and_a_new_one_holds_only_a_reference() {
    let old: Message =
        serde_json::from_str(r#"{"role":"user","text":"hi"}"#).expect("an old thread loads");
    assert!(old.attachments.is_empty());
    let (store, dir) = store();
    let json = serde_json::to_string(&with_picture(&store)).expect("serializes");
    assert!(!json.contains(&PNG[..40]), "no bytes in the thread: {json}");
    assert!(!json.contains(dir.to_string_lossy().replace('\\', "\\\\").as_str()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_default_store_lives_under_the_given_home() {
    let dir = std::env::temp_dir().join(format!("viv-att-home-{}", uuid::Uuid::new_v4()));
    let store = super::store_at(&dir).expect("opens");
    with_picture(&store);
    assert!(dir.join("attachments").exists(), "kept under the home");
    let _ = std::fs::remove_dir_all(dir);
}
