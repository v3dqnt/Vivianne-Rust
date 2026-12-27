//! Keeps saved conversations the same on a person's devices, through the service. It works on the thread files as
//! JSON and trusts nothing that comes down: the id becomes a file name only if it is plain, the folder a thread works
//! in is this device's own, its mode is Ask, and files it names are dropped.
//!
//! Nothing is ever deleted here. When both sides changed, this device's version is kept as a second conversation.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read as _, Write as _};
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{Client, Error, Request, Transport, segment};

/// The largest the service keeps, compressed, and the most one may unpack to here.
const MOST_BYTES: usize = 2 * 1024 * 1024;
const MOST_UNPACKED: u64 = 32 * 1024 * 1024;

/// Compressed, this is about a fifth of the size.
fn packed(text: &str) -> std::io::Result<Vec<u8>> {
    let mut gz = GzEncoder::new(Vec::new(), Compression::best());
    gz.write_all(text.as_bytes())?;
    gz.finish()
}

/// `None` when it is not what `packed` makes, or unpacks to more than a conversation could be.
fn unpacked(body: &str) -> Option<String> {
    let bytes = STANDARD.decode(body).ok()?;
    let mut text = String::new();
    GzDecoder::new(bytes.as_slice())
        .take(MOST_UNPACKED + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() as u64 <= MOST_UNPACKED).then_some(text)
}

/// What this device remembers between syncs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    /// The switch is the person's, kept in a file a sync never writes.
    #[serde(skip)]
    pub on: bool,
    /// Only threads changed since then are sent on their own; older ones need asking for.
    #[serde(skip)]
    pub since: u64,
    threads: BTreeMap<String, Seen>,
    /// Deleted on one side: neither fetched nor sent again.
    gone: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Seen {
    rev: u64,
    hash: String,
    /// For one that came from another device: where that device says it lives, or `Null`. It goes back with it, so
    /// changing a phone's conversation here does not make it this computer's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    home: Option<Value>,
}

/// What one sync did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub pulled: Vec<String>,
    pub pushed: Vec<String>,
    /// Both sides changed: the id of the copy holding this device's version.
    pub kept_both: Vec<String>,
    /// Not sent or not fetched, and why.
    pub skipped: Vec<(String, String)>,
}

#[derive(Deserialize)]
struct Listed {
    threads: Vec<Remote>,
}

#[derive(Deserialize)]
struct Remote {
    id: String,
    rev: u64,
    deleted: bool,
    #[serde(default)]
    body: String,
}

#[derive(Deserialize)]
struct Written {
    rev: u64,
}

fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id != "inbox"
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The thread as it is sent: without what belongs to this device.
fn portable(thread: &Value) -> Value {
    let mut out = thread.clone();
    if let Some(fields) = out.as_object_mut() {
        fields.insert("workspace".to_owned(), json!(""));
        fields.insert("mode".to_owned(), json!("ask"));
        // Where it lives is said anew by whoever sends it.
        fields.remove("home");
    }
    if let Some(history) = out.get_mut("history").and_then(Value::as_array_mut) {
        for message in history.iter_mut().filter_map(Value::as_object_mut) {
            message.remove("attachments");
        }
    }
    out
}

/// Files are not sent, so a message that came back unchanged keeps the ones it has here.
fn keep_attachments(local: &Value, incoming: &mut Value) {
    let Some(here) = local["history"].as_array() else {
        return;
    };
    let Some(there) = incoming["history"].as_array_mut() else {
        return;
    };
    for (mine, theirs) in here.iter().zip(there) {
        let files = &mine["attachments"];
        if !files.is_null() && mine["role"] == theirs["role"] && mine["text"] == theirs["text"] {
            theirs["attachments"] = files.clone();
        }
    }
}

fn hash(thread: &Value) -> String {
    let digest = Sha256::digest(portable(thread).to_string().as_bytes());
    STANDARD.encode(digest)
}

fn read(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Written beside and renamed, so a reader never sees half a file.
fn write(path: &Path, value: &Value) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    let beside = path.with_extension("syncing");
    std::fs::write(&beside, value.to_string()).map_err(|e| e.to_string())?;
    std::fs::rename(&beside, path).map_err(|e| e.to_string())
}

impl State {
    #[must_use]
    pub fn load(path: &Path) -> Self {
        read(path)
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    }

    /// # Errors
    /// The file cannot be written.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        write(
            path,
            &serde_json::to_value(self).map_err(|e| e.to_string())?,
        )
    }
}

/// Where this device's threads are kept, as the app's own store reads and writes them.
pub trait Local: Sync {
    fn ids(&self) -> Vec<String>;
    fn load(&self, id: &str) -> Option<Value>;
    /// # Errors
    /// It could not be written.
    fn save(&self, id: &str, thread: &Value) -> Result<(), String>;
    /// The right to write a thread; `None` while a run is working on it.
    fn lease(&self, id: &str) -> Option<Box<dyn Any + Send>>;
    /// The folder a thread new to this device works in.
    fn workspace(&self) -> String;
    /// The folder this one works in, when it is not like the others.
    fn workspace_for(&self, _thread: &Value) -> String {
        self.workspace()
    }
    /// Where a thread lives, for a phone to send the next message there: this computer's id and name, and the name of
    /// its folder. `Null`: it is not said.
    fn home(&self, _thread: &Value) -> Value {
        Value::Null
    }
    /// A name for a copy, unused on any device.
    fn new_id(&self) -> String;
}

impl<T: Transport> Client<T> {
    /// Removes a conversation from the service, for every device.
    ///
    /// # Errors
    /// The service refused or did not answer.
    pub async fn delete_thread(&self, id: &str) -> Result<(), Error> {
        let path = format!("/v1/threads/{}", segment(id));
        self.call::<Value>(Request::delete(path), true)
            .await
            .map(drop)
    }

    async fn fetch_thread(&self, id: &str) -> Result<Remote, Error> {
        let path = format!("/v1/threads/{}", segment(id));
        self.call(Request::get(path), true).await
    }

    /// Fetches what changed elsewhere, then sends what changed here. `all` sends older threads too.
    ///
    /// # Errors
    /// The list cannot be read. A single thread that fails is reported and the rest go on.
    pub async fn sync(
        &self,
        device: &dyn Local,
        state: &mut State,
        all: bool,
    ) -> Result<Report, Error> {
        let listed: Listed = self
            .call(Request::get("/v1/threads".to_owned()), true)
            .await?;
        let mut report = Report::default();
        for remote in listed.threads {
            self.pull(device, state, &remote, &mut report).await;
        }
        for id in device.ids().into_iter().filter(|id| plain_id(id)) {
            self.push(device, state, &id, all, &mut report).await;
        }
        Ok(report)
    }

    async fn pull(
        &self,
        device: &dyn Local,
        state: &mut State,
        remote: &Remote,
        report: &mut Report,
    ) {
        let id = remote.id.as_str();
        if !plain_id(id) {
            report
                .skipped
                .push((id.to_owned(), "not a safe name".to_owned()));
            return;
        }
        if remote.deleted {
            state.gone.insert(id.to_owned());
            return;
        }
        let seen = state.threads.get(id);
        if state.gone.contains(id) || seen.is_some_and(|s| s.rev >= remote.rev) {
            return;
        }
        if seen.is_some() && device.load(id).is_none() {
            // Deleted here since the last sync.
            state.gone.insert(id.to_owned());
            return;
        }
        let fetched = match self.fetch_thread(id).await {
            Ok(f) => f,
            Err(e) => {
                report.skipped.push((id.to_owned(), e.to_string()));
                return;
            }
        };
        // Taken after the wait, so a message said meanwhile is not refused; read under it, so a reply saved meanwhile
        // is seen.
        let Some(_held) = device.lease(id) else {
            report
                .skipped
                .push((id.to_owned(), "a run is working on it".to_owned()));
            return;
        };
        let local = device.load(id);
        let Some(mut incoming) = unpacked(&fetched.body)
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .filter(|v| v.is_object() && v["history"].is_array())
        else {
            report.skipped.push((
                id.to_owned(),
                "what came down is not a conversation".to_owned(),
            ));
            return;
        };
        let home = incoming.get("home").cloned().unwrap_or(Value::Null);
        incoming = portable(&incoming);
        incoming["id"] = json!(id);
        if !incoming["parent"]["thread"].as_str().is_none_or(plain_id) {
            incoming["parent"] = Value::Null;
        }
        incoming["workspace"] = local.as_ref().map_or_else(
            || json!(device.workspace_for(&incoming)),
            |l| l["workspace"].clone(),
        );
        if let Some(local) = &local {
            let changed_here = seen.is_none_or(|s| s.hash != hash(local));
            if changed_here && hash(local) != hash(&incoming) {
                let copy = device.new_id();
                let mut kept = local.clone();
                kept["id"] = json!(copy);
                let title = kept["title"].as_str().unwrap_or_default();
                kept["title"] = json!(format!("{title} (this device's version)"));
                if let Err(why) = device.save(&copy, &kept) {
                    report.skipped.push((id.to_owned(), why));
                    return;
                }
                report.kept_both.push(copy);
            }
        }
        if let Some(local) = &local {
            keep_attachments(local, &mut incoming);
        }
        match device.save(id, &incoming) {
            Ok(()) => {
                let seen = Seen {
                    rev: fetched.rev,
                    // What the store kept, which may not be all that was given.
                    hash: hash(&device.load(id).unwrap_or(incoming)),
                    home: Some(home),
                };
                state.threads.insert(id.to_owned(), seen);
                report.pulled.push(id.to_owned());
            }
            Err(why) => report.skipped.push((id.to_owned(), why)),
        }
    }

    async fn push(
        &self,
        device: &dyn Local,
        state: &mut State,
        id: &str,
        all: bool,
        report: &mut Report,
    ) {
        if state.gone.contains(id) {
            return;
        }
        let Some(thread) = device.load(id) else {
            return;
        };
        let unchanged = |t: &Value| state.threads.get(id).is_some_and(|s| s.hash == hash(t));
        if unchanged(&thread) {
            return;
        }
        // Read again under the lease, so half a reply is never sent: one that is stopped is taken back out here.
        let Some(held) = device.lease(id) else {
            return;
        };
        let Some(thread) = device.load(id) else {
            return;
        };
        drop(held);
        let now = hash(&thread);
        let seen = state.threads.get(id);
        let kept_copy = report.kept_both.iter().any(|c| c == id);
        let new_enough = thread["updated_at"].as_u64().unwrap_or(0) >= state.since;
        if seen.is_none() && !(all || kept_copy || new_enough) {
            return;
        }
        let base = seen.map_or(0, |s| s.rev);
        let mut sent = portable(&thread);
        let came = seen.and_then(|s| s.home.clone());
        let home = came.clone().unwrap_or_else(|| device.home(&thread));
        if !home.is_null() {
            sent["home"] = home;
        }
        let body = packed(&sent.to_string()).unwrap_or_default();
        if body.is_empty() || body.len() > MOST_BYTES {
            report
                .skipped
                .push((id.to_owned(), "too long to sync".to_owned()));
            return;
        }
        let title = thread["title"].as_str().unwrap_or_default();
        let title: String = title.chars().take(200).collect();
        let path = format!("/v1/threads/{}", segment(id));
        let sent = json!({ "base_rev": base, "title": title, "body": STANDARD.encode(body) });
        match self.call::<Written>(Request::put(path, sent), true).await {
            Ok(written) => {
                let seen = Seen {
                    rev: written.rev,
                    hash: now,
                    home: came,
                };
                state.threads.insert(id.to_owned(), seen);
                report.pushed.push(id.to_owned());
            }
            Err(e) => report.skipped.push((id.to_owned(), e.to_string())),
        }
    }
}
