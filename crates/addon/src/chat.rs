//! A conversation: its calls, and the stream of what changed, one JSON array per batch.

use std::path::PathBuf;
use std::sync::{Arc, Weak};

use napi::bindgen_prelude::AsyncTask;
use napi::threadsafe_function::{ErrorStrategy, ThreadsafeFunction, ThreadsafeFunctionCallMode};
use napi::{Env, Error, JsFunction, Result, Task};
use napi_derive::napi;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use vivianne_core::Thinking;
use vivianne_host::chat::attachments::attached;
use vivianne_host::chat::cards::drawn;
use vivianne_host::chat::controller::{Chat, ChatUpdate, Message, choices_here};
use vivianne_host::chat::setup::new_session;
use vivianne_host::chat::shown::shown;

use crate::job::Job;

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

#[allow(dead_code)]
/// What the message box's menu of approval modes and file access offers. Finding out may start a process.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn composer_choices() -> AsyncTask<Job> {
    Job::task(|| json(&choices_here()))
}

#[allow(dead_code)]
/// What the message box shows of the files to be attached; folders and what cannot be read are left out.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn attached_files(paths: Vec<String>) -> AsyncTask<Job> {
    Job::task(move || json(&attached(&paths)))
}

#[allow(clippy::needless_pass_by_value, dead_code)]
/// A message as it is to be drawn.
#[napi(catch_unwind)]
pub fn shown_message(text: String, revealed: bool) -> Result<String> {
    json(&shown(&text, revealed))
}

#[allow(clippy::needless_pass_by_value, dead_code)]
/// A reply as text and cards, in order.
#[napi(catch_unwind)]
pub fn reply_parts(reply: String) -> Result<String> {
    json(&drawn(&reply))
}

pub(crate) fn failed(why: impl std::fmt::Display) -> Error {
    Error::from_reason(why.to_string())
}

pub(crate) fn json(value: &impl Serialize) -> Result<String> {
    serde_json::to_string(value).map_err(failed)
}

/// One of a fixed set of words, such as a mode.
pub(crate) fn word<T: DeserializeOwned>(word: String) -> Result<T> {
    serde_json::from_value(serde_json::Value::String(word)).map_err(failed)
}

/// Shows what the chat asks to have notified; the answer goes back to it.
pub(crate) fn show(chat: &Weak<Chat>, update: &ChatUpdate) {
    let ChatUpdate::Notify(note) = update else {
        return;
    };
    let (chat, tag) = (chat.clone(), note.tag.clone());
    vivianne_host::notify::show(
        &note.tag,
        &note.title,
        &note.body,
        note.quick,
        move |choice| {
            if let Some(chat) = chat.upgrade() {
                chat.chosen(&tag, choice);
            }
        },
    );
}

/// What to offer while typing, looked up off the interface's thread: it walks the project.
pub struct Suggest {
    chat: Arc<Chat>,
    text: String,
    cursor: u32,
}

impl Suggest {
    pub(crate) fn new(chat: Arc<Chat>, text: String, cursor: u32) -> Self {
        Self { chat, text, cursor }
    }
}

impl std::fmt::Debug for Suggest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Suggest").finish_non_exhaustive()
    }
}

impl Task for Suggest {
    type Output = String;
    type JsValue = String;

    fn compute(&mut self) -> Result<String> {
        json(&self.chat.suggest(&self.text, self.cursor as usize))
    }

    fn resolve(&mut self, _: Env, output: String) -> Result<String> {
        Ok(output)
    }
}

#[napi]
pub struct ChatHandle {
    pub(crate) chat: Arc<Chat>,
}

impl std::fmt::Debug for ChatHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatHandle").finish_non_exhaustive()
    }
}

#[allow(clippy::needless_pass_by_value)]
/// Hands `rx` to a JavaScript function, one JSON array per batch. `each` sees every update first.
pub(crate) fn listener<T: Serialize + Send + 'static>(
    env: Env,
    runtime: &Runtime,
    on_updates: JsFunction,
    mut rx: UnboundedReceiver<T>,
    each: impl Fn(&T) + Send + 'static,
) -> Result<()> {
    let mut listener: ThreadsafeFunction<String, ErrorStrategy::Fatal> =
        on_updates.create_threadsafe_function(0, |ctx| Ok(vec![ctx.value]))?;
    listener.unref(&env)?;
    runtime.spawn(async move {
        while let Some(first) = rx.recv().await {
            let mut batch = vec![first];
            while let Ok(more) = rx.try_recv() {
                batch.push(more);
            }
            batch.iter().for_each(&each);
            if let Ok(json) = serde_json::to_string(&batch) {
                listener.call(json, ThreadsafeFunctionCallMode::NonBlocking);
            }
        }
    });
    Ok(())
}

/// A new conversation in `workspace`. Listening does not keep the program running by itself.
#[napi(
    catch_unwind,
    ts_args_type = "workspace: string, onUpdates: (json: string) => void"
)]
#[allow(clippy::semicolon_if_nothing_returned, dead_code)]
pub fn open_chat(env: Env, workspace: String, on_updates: JsFunction) -> Result<ChatHandle> {
    let runtime = crate::runtime()?;
    let workspace = PathBuf::from(workspace);
    if !workspace.is_dir() {
        return Err(failed(format!("not a folder: {}", workspace.display())));
    }
    let (session, selection) = new_session(&runtime, &workspace).map_err(failed)?;
    let (tx, rx) = unbounded_channel();
    let chat = Chat::new(session, selection, workspace, tx);
    let shown = Arc::downgrade(&chat);
    listener(env, &runtime, on_updates, rx, move |update| {
        show(&shown, update)
    })?;
    Ok(ChatHandle { chat })
}

#[napi]
impl ChatHandle {
    #[allow(clippy::needless_pass_by_value)]
    /// The sign-in run in a terminal worked.
    #[napi(catch_unwind)]
    pub fn signed_in(&self, name: String) {
        self.chat.signed_in(&name);
    }

    #[allow(clippy::needless_pass_by_value)]
    /// A message as JSON: `{text, quotes, attachments, thinking}`. Answers how much was taken: `all`, `words` or
    /// `nothing`.
    #[napi(catch_unwind)]
    pub fn send(&self, message: String) -> Result<String> {
        let sent: Sent = serde_json::from_str(&message).map_err(failed)?;
        let taken = self.chat.send_typed(Message {
            text: sent.text,
            quotes: sent.quotes,
            attachments: sent.attachments,
            thinking: sent.thinking,
        });
        json(&taken)
    }

    #[napi(catch_unwind)]
    pub fn cancel(&self) {
        self.chat.cancel();
    }

    /// Says a queued message to the run under way now, instead of when the turn ends. `false` if it could not be.
    #[napi(catch_unwind)]
    pub fn read_now(&self, id: u32) -> bool {
        self.chat.read_now(id)
    }

    /// Takes a queued message back, unsent. `false` if it was not queued.
    #[napi(catch_unwind)]
    pub fn unqueue(&self, id: u32) -> bool {
        self.chat.unqueue(id)
    }

    #[allow(clippy::needless_pass_by_value)]
    /// The person's answer to a request that waits; `false` if it no longer does.
    #[napi(catch_unwind)]
    pub fn answer(&self, id: String, allow: bool) -> bool {
        self.chat.answer(&id, allow)
    }

    #[allow(clippy::needless_pass_by_value)]
    /// The person's answers to the agent's questions, as JSON (`{ "answers": [...] }`). Returns `null` once it is
    /// taken, or the reason it was refused, in which case the question stays open.
    #[napi(catch_unwind)]
    pub fn answer_questions(&self, id: String, answer: String) -> Result<Option<String>> {
        let answer = serde_json::from_str(&answer).map_err(failed)?;
        Ok(self.chat.answer_questions(&id, answer).err())
    }

    /// The whole transcript, as JSON.
    /// The background work and the newest run, or `null`. Ask on a timer while the chat shows.
    #[napi(catch_unwind)]
    pub fn work(&self) -> Result<String> {
        json(&self.chat.work())
    }

    #[allow(clippy::needless_pass_by_value)]
    #[napi(catch_unwind)]
    pub fn job_output(&self, id: String) -> Result<String> {
        self.chat.job_output(&id).map_err(failed)
    }

    #[allow(clippy::needless_pass_by_value)]
    #[napi(catch_unwind)]
    pub fn stop_job(&self, id: String) -> Result<()> {
        self.chat.stop_job(&id).map_err(failed)
    }

    #[allow(clippy::needless_pass_by_value)]
    #[napi(catch_unwind)]
    pub fn stop_subagent(&self, id: String) -> Result<()> {
        self.chat.stop_subagent(&id).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn items(&self) -> Result<String> {
        serde_json::to_string(&self.chat.items()).map_err(failed)
    }
}
