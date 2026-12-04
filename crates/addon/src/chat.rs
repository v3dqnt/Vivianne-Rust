//! A conversation: its calls, and the stream of what changed, one JSON array per batch.

use std::path::PathBuf;
use std::sync::Arc;

use napi::threadsafe_function::{ErrorStrategy, ThreadsafeFunction, ThreadsafeFunctionCallMode};
use napi::{Env, Error, JsFunction, Result};
use napi_derive::napi;
use serde::Deserialize;
use tokio::sync::mpsc::unbounded_channel;
use vivianne_core::Thinking;
use vivianne_host::chat::controller::{Chat, Message};
use vivianne_host::chat::setup::new_session;

#[derive(Deserialize)]
struct Sent {
    text: String,
    #[serde(default)]
    quotes: Vec<String>,
    #[serde(default)]
    attachments: Vec<PathBuf>,
    #[serde(default)]
    thinking: Thinking,
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::from_reason(why.to_string())
}

#[napi]
pub struct ChatHandle {
    chat: Arc<Chat>,
}

impl std::fmt::Debug for ChatHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatHandle").finish_non_exhaustive()
    }
}

/// A new conversation in `workspace`. Listening does not keep the program running by itself.
#[napi(catch_unwind, ts_args_type = "workspace: string, onUpdates: (json: string) => void")]
pub fn open_chat(env: Env, workspace: String, on_updates: JsFunction) -> Result<ChatHandle> {
    let runtime = crate::runtime()?;
    let workspace = PathBuf::from(workspace);
    if !workspace.is_dir() {
        return Err(failed(format!("not a folder: {}", workspace.display())));
    }
    let mut listener: ThreadsafeFunction<String, ErrorStrategy::Fatal> =
        on_updates.create_threadsafe_function(0, |ctx| Ok(vec![ctx.value]))?;
    listener.unref(&env)?;
    let (session, selection) = new_session(&runtime, &workspace).map_err(failed)?;
    let (tx, mut rx) = unbounded_channel();
    let chat = Chat::new(session, selection, workspace, tx);
    runtime.spawn(async move {
        while let Some(first) = rx.recv().await {
            let mut batch = vec![first];
            while let Ok(more) = rx.try_recv() {
                batch.push(more);
            }
            if let Ok(json) = serde_json::to_string(&batch) {
                listener.call(json, ThreadsafeFunctionCallMode::NonBlocking);
            }
        }
    });
    Ok(ChatHandle { chat })
}

#[napi]
impl ChatHandle {
    /// A message as JSON: `{text, quotes, attachments, thinking}`.
    #[napi(catch_unwind)]
    pub fn send(&self, json: String) -> Result<()> {
        let sent: Sent = serde_json::from_str(&json).map_err(failed)?;
        self.chat.send(Message {
            text: sent.text,
            quotes: sent.quotes,
            attachments: sent.attachments,
            thinking: sent.thinking,
        });
        Ok(())
    }

    #[napi(catch_unwind)]
    pub fn cancel(&self) {
        self.chat.cancel();
    }

    /// The person's answer to a request that waits; `false` if it no longer does.
    #[napi(catch_unwind)]
    pub fn answer(&self, id: String, allow: bool) -> bool {
        self.chat.answer(&id, allow)
    }

    /// The whole transcript, as JSON.
    #[napi(catch_unwind)]
    pub fn items(&self) -> Result<String> {
        serde_json::to_string(&self.chat.items()).map_err(failed)
    }
}
