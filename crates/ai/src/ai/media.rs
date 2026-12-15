//! Pictures, video and sound from the hosted media services: fal.ai and Higgsfield. Both work the same way: a request
//! is put in a queue, its status is asked until it is done, and the finished files are named by URL. The URLs expire,
//! so each file is downloaded under `~/.viv/agent/media/`.
//!
//! The key goes only to the service's own host: a status or result URL on any other host is refused, and the files
//! themselves are fetched without it. The parts that read the services' answers (`parse_*`) are the tested part.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

/// A hosted media service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    Fal,
    Higgsfield,
}

impl Service {
    pub const ALL: [Self; 2] = [Self::Fal, Self::Higgsfield];

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "fal" => Some(Self::Fal),
            "higgsfield" => Some(Self::Higgsfield),
            _ => None,
        }
    }

    /// The id its key is saved under.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Fal => "fal",
            Self::Higgsfield => "higgsfield",
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Fal => "fal.ai",
            Self::Higgsfield => "Higgsfield",
        }
    }

    /// The host the key may be sent to.
    fn host(self) -> &'static str {
        match self {
            Self::Fal => "queue.fal.run",
            Self::Higgsfield => "api.higgsfield.ai",
        }
    }
}

/// What a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Image,
    Video,
    Audio,
}

impl Kind {
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "image" => Some(Self::Image),
            "video" => Some(Self::Video),
            "audio" => Some(Self::Audio),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
        }
    }
}

/// The key for `service`: the one saved from Settings, else the environment (`FAL_KEY`; `HF_API_KEY_ID` and
/// `HF_API_KEY_SECRET`). Higgsfield's is `id:secret`.
#[must_use]
pub fn key(service: Service) -> Option<String> {
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
    if let Some(saved) = crate::host::stored_api_key(service.id()).filter(|k| !k.trim().is_empty()) {
        return Some(saved.trim().to_owned());
    }
    match service {
        Service::Fal => env("FAL_KEY"),
        Service::Higgsfield => Some(format!("{}:{}", env("HF_API_KEY_ID")?, env("HF_API_KEY_SECRET")?)),
    }
}

/// Whether a model id is one this can put in a URL: letters, digits and `-_./`, no `..`.
#[must_use]
pub fn valid_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 200
        && !model.contains("..")
        && !model.starts_with('/')
        && model.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
}

/// Where a request was put, from the answer to submitting it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queued {
    pub status_url: String,
    /// fal keeps the result apart from the status; Higgsfield puts it in the status.
    pub response_url: Option<String>,
}

pub fn parse_submit(v: &Value) -> Result<Queued, String> {
    let url = |name: &str| v.get(name).and_then(Value::as_str).map(str::to_owned);
    Ok(Queued {
        status_url: url("status_url").ok_or_else(|| problem(v, "The service did not say where to ask about the request"))?,
        response_url: url("response_url"),
    })
}

/// How a request stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Waiting,
    Done,
    Failed(String),
}

pub fn parse_status(service: Service, v: &Value) -> Status {
    let status = v.get("status").and_then(Value::as_str).unwrap_or("");
    match (service, status) {
        (Service::Fal, "COMPLETED") if v.get("error").is_some_and(|e| !e.is_null()) => Status::Failed(problem(v, "The model failed")),
        (Service::Fal, "COMPLETED") | (Service::Higgsfield, "completed") => Status::Done,
        (Service::Higgsfield, "failed") => Status::Failed(problem(v, "The model failed")),
        (Service::Higgsfield, "nsfw") => Status::Failed("Higgsfield refused it as unsafe content (not charged).".to_owned()),
        (Service::Higgsfield, "canceled") => Status::Failed("The request was cancelled.".to_owned()),
        _ => Status::Waiting,
    }
}

fn problem(v: &Value, fallback: &str) -> String {
    let said = ["error", "detail", "message"]
        .iter()
        .find_map(|k| v.get(*k))
        .map(|e| e.as_str().map_or_else(|| e.to_string(), str::to_owned));
    match said {
        Some(s) => format!("{fallback}: {}", s.chars().take(300).collect::<String>()),
        None => format!("{fallback}."),
    }
}

/// A finished file the service names, before it is downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub url: String,
    pub kind: Kind,
    pub media_type: Option<String>,
}

/// Every file in a result: `images[]`, `image`, `video`, `audio`, `audios[]`, `audio_url`; each `{url, content_type}`
/// or a bare URL. Only https URLs count.
pub fn parse_outputs(v: &Value) -> Vec<Output> {
    let mut out = Vec::new();
    let mut take = |item: &Value, kind: Kind| {
        let (url, media_type) = match item {
            Value::String(s) => (Some(s.clone()), None),
            Value::Object(o) => (
                o.get("url").and_then(Value::as_str).map(str::to_owned),
                o.get("content_type").and_then(Value::as_str).map(str::to_owned),
            ),
            _ => (None, None),
        };
        if let Some(url) = url.filter(|u| u.starts_with("https://")) {
            out.push(Output { url, kind, media_type });
        }
    };
    for (field, kind) in [("images", Kind::Image), ("audios", Kind::Audio), ("videos", Kind::Video)] {
        for item in v.get(field).and_then(Value::as_array).into_iter().flatten() {
            take(item, kind);
        }
    }
    for (field, kind) in [("image", Kind::Image), ("video", Kind::Video), ("audio", Kind::Audio), ("audio_url", Kind::Audio), ("audio_file", Kind::Audio)] {
        if let Some(item) = v.get(field) {
            take(item, kind);
        }
    }
    out
}

/// The file ending for a file, from its media type, else its URL, else its kind.
#[must_use]
pub fn ending(kind: Kind, media_type: Option<&str>, url: &str) -> &'static str {
    let by_type = match media_type.unwrap_or("") {
        "image/png" => Some("png"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/webp" => Some("webp"),
        "image/gif" => Some("gif"),
        "video/mp4" => Some("mp4"),
        "video/webm" => Some("webm"),
        "video/quicktime" => Some("mov"),
        "audio/mpeg" | "audio/mp3" => Some("mp3"),
        "audio/wav" | "audio/x-wav" => Some("wav"),
        "audio/ogg" => Some("ogg"),
        _ => None,
    };
    if let Some(e) = by_type {
        return e;
    }
    let path = url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    for e in ["png", "jpg", "jpeg", "webp", "gif", "mp4", "webm", "mov", "mp3", "wav", "ogg", "m4a"] {
        if path.ends_with(&format!(".{e}")) {
            return if e == "jpeg" { "jpg" } else { e };
        }
    }
    match kind {
        Kind::Image => "png",
        Kind::Video => "mp4",
        Kind::Audio => "mp3",
    }
}

/// A downloaded file.
#[derive(Debug, Clone, Serialize)]
pub struct Saved {
    pub path: PathBuf,
    pub kind: Kind,
}

/// The longest a file may be.
const MOST_BYTES: usize = 300 * 1024 * 1024;
/// How long one HTTP call may take before it counts as failed.
const CALL: Duration = Duration::from_secs(60);
/// How long a download may take.
const DOWNLOAD: Duration = Duration::from_secs(5 * 60);
/// Failed status checks in a row before giving up.
const MOST_MISSES: u32 = 5;

impl Kind {
    /// How long a job of this kind may wait in the queue and run, all told.
    #[must_use]
    pub fn deadline(self) -> Duration {
        match self {
            Self::Image | Self::Audio => Duration::from_secs(4 * 60),
            Self::Video => Duration::from_secs(12 * 60),
        }
    }
}

/// The model picked for one kind in Settings: `media.<kind>` = `{service, model}` in `settings.json`. Nothing picked
/// means that kind is off; there are no defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Pick {
    pub service: String,
    pub model: String,
}

impl Pick {
    fn service(&self) -> Option<Service> {
        Service::parse(&self.service)
    }
}

/// The pick for `kind` from these settings, if it names a known service and a valid model id.
#[must_use]
pub fn pick_in(settings: &Value, kind: Kind) -> Option<Pick> {
    let pick: Pick = serde_json::from_value(settings.get("media")?.get(kind.name())?.clone()).ok()?;
    (pick.service().is_some() && valid_model(&pick.model)).then_some(pick)
}

#[must_use]
pub fn pick(kind: Kind) -> Option<Pick> {
    pick_in(&crate::host::settings_blocking(), kind)
}

/// The kinds that have a model picked and a key for its service: what the tool may make now.
#[must_use]
pub fn ready_kinds() -> Vec<(Kind, Pick)> {
    let settings = crate::host::settings_blocking();
    [Kind::Image, Kind::Video, Kind::Audio]
        .into_iter()
        .filter_map(|k| pick_in(&settings, k).map(|p| (k, p)))
        .filter(|(_, p)| p.service().and_then(key).is_some())
        .collect()
}

/// Picks a model for `kind`, or turns it off with `None`.
///
/// # Errors
/// A bad model id, or settings that could not be written.
pub async fn set_pick(kind: Kind, pick: Option<Pick>) -> Result<(), String> {
    if let Some(p) = &pick {
        if p.service().is_none() {
            return Err(format!("There is no media service called {}.", p.service));
        }
        if !valid_model(&p.model) {
            return Err(format!("{} is not a model id.", p.model));
        }
    }
    let value = pick.map(|p| serde_json::to_value(p).unwrap_or(Value::Null));
    crate::host::update_settings(move |s| {
        if !s.get("media").is_some_and(Value::is_object) {
            s["media"] = serde_json::json!({});
        }
        match value {
            Some(v) => s["media"][kind.name()] = v,
            None => {
                if let Some(m) = s["media"].as_object_mut() {
                    m.remove(kind.name());
                }
            }
        }
    })
    .await
}

fn on_host(service: Service, url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split('/').next())
        .is_some_and(|host| host == service.host())
}

fn authorised(request: reqwest::RequestBuilder, key: &str) -> reqwest::RequestBuilder {
    request
        .header("Authorization", format!("Key {key}"))
        .header("Accept", "application/json")
        .header("User-Agent", "vivianne")
        .timeout(CALL)
}

/// Why a call failed, and whether trying again may help.
#[derive(Debug)]
struct Failed {
    why: String,
    again: bool,
}

impl Failed {
    fn send(e: &reqwest::Error) -> Self {
        let why = if e.is_timeout() { "The service did not answer in time".to_owned() } else { format!("Could not reach the service: {e}") };
        Self { why, again: e.is_timeout() || e.is_connect() || e.is_request() }
    }
}

async fn json_of(response: reqwest::Response) -> Result<Value, Failed> {
    let status = response.status();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    let code = status.as_u16();
    if code == 401 || code == 403 {
        return Err(Failed { why: "The key was refused. Check it in Settings, Providers, Media.".to_owned(), again: false });
    }
    if code == 402 {
        return Err(Failed { why: problem(&body, "Out of credits with the service"), again: false });
    }
    if !status.is_success() {
        return Err(Failed { why: problem(&body, &format!("The service answered {status}")), again: code == 429 || status.is_server_error() });
    }
    Ok(body)
}

/// Waits before try number `n` (from 1): 1 s, 2 s, 4 s, at most 8 s.
fn backoff(n: u32) -> Duration {
    Duration::from_secs(1u64 << n.saturating_sub(1).min(3))
}

async fn get_json(url: &str, key: &str) -> Result<Value, Failed> {
    let response = authorised(super::http::client().get(url), key).send().await.map_err(|e| Failed::send(&e))?;
    json_of(response).await
}

/// Asks the service to stop a job, best effort: it is not charged for, or charged for less, and a slot is freed.
async fn cancel(service: Service, status_url: &str, key: &str) {
    let Some(base) = status_url.strip_suffix("/status") else { return };
    let url = format!("{base}/cancel");
    let client = super::http::client();
    let request = match service {
        Service::Fal => client.put(&url),
        Service::Higgsfield => client.post(&url),
    };
    let _ = authorised(request, key).send().await;
}

/// Makes something with `model` from `input`, and saves what comes back in `folder`, named `stem-1.png` and on.
///
/// Safeguards: every call has a time limit; a submit is retried only when it surely did not arrive (a refused
/// connection), with an idempotency key so a retry is never billed twice; status checks ride out a few failures in a
/// row; the whole job has the kind's deadline, after which the service is asked to cancel it; downloads are size-capped,
/// retried, and written to a temporary name first so a broken one never leaves half a file.
///
/// # Errors
/// No key, a bad model id, a refusal, a failure, a deadline passed, nothing made, or a download that failed.
pub async fn generate(service: Service, model: &str, kind: Kind, input: &Value, folder: &Path, stem: &str) -> Result<Vec<Saved>, String> {
    let key = key(service).ok_or_else(|| format!("No {} key. Add one in Settings, Providers, Media.", service.name()))?;
    if !valid_model(model) {
        return Err(format!("{model} is not a model id."));
    }
    let client = super::http::client();
    let submit = format!("https://{}/{model}", service.host());
    let idempotency = uuid::Uuid::new_v4().to_string();
    let mut tries = 0;
    let queued = loop {
        tries += 1;
        let sent = authorised(client.post(&submit), &key).header("Idempotency-Key", &idempotency).json(input).send().await;
        let result = match sent {
            Ok(response) => json_of(response).await,
            // Only a connection that never opened is surely not a job yet.
            Err(e) => Err(Failed { again: e.is_connect(), ..Failed::send(&e) }),
        };
        match result {
            Ok(body) => break parse_submit(&body)?,
            Err(f) if f.again && tries < 3 => tokio::time::sleep(backoff(tries)).await,
            Err(f) => return Err(f.why),
        }
    };
    for url in std::iter::once(&queued.status_url).chain(queued.response_url.iter()) {
        if !on_host(service, url) {
            return Err(format!("{} pointed somewhere else ({url}); nothing was sent there.", service.name()));
        }
    }
    let started = std::time::Instant::now();
    let deadline = kind.deadline();
    let mut misses = 0;
    let mut wait = Duration::from_millis(800);
    let finished = loop {
        tokio::time::sleep(wait).await;
        // Poll quickly at first, then less often: most images finish in seconds, video takes minutes.
        wait = (wait * 3 / 2).min(Duration::from_secs(6));
        if started.elapsed() > deadline {
            cancel(service, &queued.status_url, &key).await;
            return Err(format!("It took longer than {} minutes, so it was cancelled; nothing was saved.", deadline.as_secs() / 60));
        }
        match get_json(&queued.status_url, &key).await {
            Ok(status) => {
                misses = 0;
                match parse_status(service, &status) {
                    Status::Done => break status,
                    Status::Failed(why) => return Err(why),
                    Status::Waiting => {}
                }
            }
            Err(f) if f.again && misses + 1 < MOST_MISSES => misses += 1,
            Err(f) => {
                cancel(service, &queued.status_url, &key).await;
                return Err(format!("{} (lost track of the job; asked the service to cancel it).", f.why));
            }
        }
    };
    let result = match &queued.response_url {
        Some(url) => {
            let mut tries = 0;
            loop {
                tries += 1;
                match get_json(url, &key).await {
                    Ok(body) => break body,
                    Err(f) if f.again && tries < 3 => tokio::time::sleep(backoff(tries)).await,
                    Err(f) => return Err(f.why),
                }
            }
        }
        None => finished,
    };
    let outputs = parse_outputs(&result);
    if outputs.is_empty() {
        return Err("The model finished but gave back no file.".to_owned());
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let mut saved = Vec::new();
    for (n, output) in outputs.iter().enumerate().take(8) {
        let mut tries = 0;
        let path = loop {
            tries += 1;
            match download(output, folder, &format!("{stem}-{}", n + 1)).await {
                Ok(path) => break path,
                Err(f) if f.again && tries < 3 => tokio::time::sleep(backoff(tries)).await,
                Err(f) => return Err(f.why),
            }
        };
        saved.push(Saved { path, kind: output.kind });
    }
    Ok(saved)
}

/// Fetches one file without the key, streaming it so a file over the cap is stopped early, into `<name>.part` and then
/// renamed.
async fn download(output: &Output, folder: &Path, name: &str) -> Result<PathBuf, Failed> {
    use futures::StreamExt;
    let what = output.kind.name();
    let response = super::http::client().get(&output.url).timeout(DOWNLOAD).send().await.map_err(|e| Failed::send(&e))?;
    let status = response.status();
    if !status.is_success() {
        return Err(Failed { why: format!("Downloading the {what} failed: {status}"), again: status.is_server_error() || status.as_u16() == 429 });
    }
    let too_big = || Failed { why: format!("The {what} is too big to keep (over 300 MiB)."), again: false };
    if response.content_length().is_some_and(|l| l > MOST_BYTES as u64) {
        return Err(too_big());
    }
    let media_type = output.media_type.clone().or_else(|| {
        response.headers().get("content-type").and_then(|v| v.to_str().ok()).map(|v| v.split(';').next().unwrap_or("").trim().to_owned())
    });
    let path = folder.join(format!("{name}.{}", ending(output.kind, media_type.as_deref(), &output.url)));
    let part = path.with_extension("part");
    let mut bytes = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| Failed::send(&e))?;
        if bytes.len() + chunk.len() > MOST_BYTES {
            return Err(too_big());
        }
        bytes.extend_from_slice(&chunk);
    }
    if bytes.is_empty() {
        return Err(Failed { why: format!("The {what} came back empty."), again: true });
    }
    let fail = |e: std::io::Error| Failed { why: e.to_string(), again: false };
    std::fs::write(&part, &bytes).map_err(fail)?;
    std::fs::rename(&part, &path).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        fail(e)
    })?;
    Ok(path)
}

/// The input a model is given for a plain prompt: `text` for speech, `prompt` for everything else.
#[must_use]
pub fn input_for(kind: Kind, model: &str, prompt: &str, extra: Option<&Value>) -> Value {
    let field = if kind == Kind::Audio && model.contains("tts") { "text" } else { "prompt" };
    let mut input = serde_json::json!({ field: prompt });
    if let (Some(Value::Object(more)), Some(object)) = (extra, input.as_object_mut()) {
        for (k, v) in more {
            object.insert(k.clone(), v.clone());
        }
    }
    input
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_submit_says_where_to_ask() {
        let fal = json!({"request_id": "1", "status_url": "https://queue.fal.run/fal-ai/flux/requests/1/status", "response_url": "https://queue.fal.run/fal-ai/flux/requests/1"});
        let q = parse_submit(&fal).unwrap();
        assert!(on_host(Service::Fal, &q.status_url) && q.response_url.is_some());
        let hf = json!({"status": "queued", "request_id": "2", "status_url": "https://api.higgsfield.ai/requests/2/status"});
        assert_eq!(parse_submit(&hf).unwrap().response_url, None);
        assert!(parse_submit(&json!({"detail": "bad"})).unwrap_err().contains("bad"));
        assert!(!on_host(Service::Fal, "https://evil.example/queue.fal.run/x"));
        assert!(!on_host(Service::Higgsfield, "http://api.higgsfield.ai/x"));
    }

    #[test]
    fn statuses_are_read_per_service() {
        assert_eq!(parse_status(Service::Fal, &json!({"status": "IN_QUEUE"})), Status::Waiting);
        assert_eq!(parse_status(Service::Fal, &json!({"status": "COMPLETED"})), Status::Done);
        assert!(matches!(parse_status(Service::Fal, &json!({"status": "COMPLETED", "error": "oom"})), Status::Failed(w) if w.contains("oom")));
        assert_eq!(parse_status(Service::Higgsfield, &json!({"status": "in_progress"})), Status::Waiting);
        assert!(matches!(parse_status(Service::Higgsfield, &json!({"status": "nsfw"})), Status::Failed(_)));
    }

    #[test]
    fn outputs_are_found_in_every_shape() {
        let image = json!({"images": [{"url": "https://v3.fal.media/a.jpeg", "content_type": "image/jpeg"}], "seed": 1});
        assert_eq!(parse_outputs(&image), [Output { url: "https://v3.fal.media/a.jpeg".into(), kind: Kind::Image, media_type: Some("image/jpeg".into()) }]);
        assert_eq!(parse_outputs(&json!({"video": {"url": "https://x/v.mp4"}}))[0].kind, Kind::Video);
        assert_eq!(parse_outputs(&json!({"audio_url": "https://x/s.mp3"}))[0].kind, Kind::Audio);
        assert_eq!(parse_outputs(&json!({"status": "completed", "audios": [{"url": "https://x/1.wav"}, {"url": "https://x/2.wav"}]})).len(), 2);
        assert!(parse_outputs(&json!({"image": {"url": "http://x/plain.png"}})).is_empty());
        assert!(parse_outputs(&json!({"image": {"url": "file:///etc/passwd"}})).is_empty());
    }

    #[test]
    fn endings_come_from_the_type_then_the_url() {
        assert_eq!(ending(Kind::Image, Some("image/jpeg"), "https://x/a"), "jpg");
        assert_eq!(ending(Kind::Video, None, "https://x/clip.webm?sig=1"), "webm");
        assert_eq!(ending(Kind::Audio, None, "https://x/noext"), "mp3");
    }

    #[test]
    fn a_kind_is_off_until_a_model_is_picked() {
        let settings = json!({"media": {"image": {"service": "fal", "model": "fal-ai/flux/schnell"}, "video": {"service": "nope", "model": "x"}, "audio": {"service": "fal", "model": "../x"}}});
        assert_eq!(pick_in(&settings, Kind::Image).unwrap().model, "fal-ai/flux/schnell");
        assert!(pick_in(&settings, Kind::Video).is_none() && pick_in(&settings, Kind::Audio).is_none());
        assert!(pick_in(&json!({}), Kind::Image).is_none());
        assert!(Kind::Video.deadline() > Kind::Image.deadline());
        assert_eq!((backoff(1), backoff(3), backoff(9)), (Duration::from_secs(1), Duration::from_secs(4), Duration::from_secs(8)));
    }

    #[test]
    fn model_ids_are_checked_and_prompts_land_in_the_right_field() {
        assert!(valid_model("fal-ai/flux/schnell") && valid_model("higgsfield-ai/soul/v2/standard"));
        assert!(!valid_model("../secrets") && !valid_model("a b") && !valid_model("/root") && !valid_model("x?y=1"));
        assert_eq!(input_for(Kind::Audio, "xai/tts/v1", "hi", None), json!({"text": "hi"}));
        assert_eq!(input_for(Kind::Video, "fal-ai/veo3.1/fast", "a cat", Some(&json!({"duration": "4s"}))), json!({"prompt": "a cat", "duration": "4s"}));
    }
}
