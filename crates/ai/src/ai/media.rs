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

    /// The model used when none is named.
    #[must_use]
    pub fn default_model(self, kind: Kind) -> Option<&'static str> {
        match (self, kind) {
            (Self::Fal, Kind::Image) => Some("fal-ai/flux/schnell"),
            (Self::Fal, Kind::Video) => Some("fal-ai/veo3.1/fast"),
            (Self::Fal, Kind::Audio) => Some("xai/tts/v1"),
            (Self::Higgsfield, Kind::Image) => Some("higgsfield-ai/soul/v2/standard"),
            (Self::Higgsfield, _) => None,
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
/// How long a request may take, all told.
const LONGEST: Duration = Duration::from_secs(15 * 60);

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
}

async fn json_of(response: reqwest::Response) -> Result<Value, String> {
    let status = response.status();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err("The key was refused. Check it in Settings, Providers, Media.".to_owned());
    }
    if !status.is_success() {
        return Err(problem(&body, &format!("The service answered {status}")));
    }
    Ok(body)
}

/// Makes something with `model` from `input`, and saves what comes back in `folder`, named `stem-1.png` and on.
///
/// # Errors
/// No key, a bad model id, a refusal, a failure, nothing made, or a download that failed.
pub async fn generate(service: Service, model: &str, input: &Value, folder: &Path, stem: &str) -> Result<Vec<Saved>, String> {
    let key = key(service).ok_or_else(|| format!("No {} key. Add one in Settings, Providers, Media.", service.name()))?;
    if !valid_model(model) {
        return Err(format!("{model} is not a model id."));
    }
    let client = super::http::client();
    let submit = format!("https://{}/{model}", service.host());
    let queued = parse_submit(&json_of(authorised(client.post(&submit), &key).json(input).send().await.map_err(|e| e.to_string())?).await?)?;
    for url in std::iter::once(&queued.status_url).chain(queued.response_url.iter()) {
        if !on_host(service, url) {
            return Err(format!("{} pointed somewhere else ({url}); nothing was sent there.", service.name()));
        }
    }
    let started = std::time::Instant::now();
    let finished = loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let status = json_of(authorised(client.get(&queued.status_url), &key).send().await.map_err(|e| e.to_string())?).await?;
        match parse_status(service, &status) {
            Status::Done => break status,
            Status::Failed(why) => return Err(why),
            Status::Waiting if started.elapsed() > LONGEST => return Err("It took too long; nothing was saved.".to_owned()),
            Status::Waiting => {}
        }
    };
    let result = match &queued.response_url {
        Some(url) => json_of(authorised(client.get(url), &key).send().await.map_err(|e| e.to_string())?).await?,
        None => finished,
    };
    let outputs = parse_outputs(&result);
    if outputs.is_empty() {
        return Err("The model finished but gave back no file.".to_owned());
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let mut saved = Vec::new();
    for (n, output) in outputs.iter().enumerate().take(8) {
        // The files are fetched without the key.
        let response = client.get(&output.url).send().await.map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!("Downloading the {} failed: {}", output.kind.name(), response.status()));
        }
        if response.content_length().is_some_and(|l| l as usize > MOST_BYTES) {
            return Err(format!("The {} is too big to keep.", output.kind.name()));
        }
        let media_type = output.media_type.clone().or_else(|| {
            response.headers().get("content-type").and_then(|v| v.to_str().ok()).map(|v| v.split(';').next().unwrap_or("").trim().to_owned())
        });
        let bytes = response.bytes().await.map_err(|e| e.to_string())?;
        if bytes.len() > MOST_BYTES {
            return Err(format!("The {} is too big to keep.", output.kind.name()));
        }
        let path = folder.join(format!("{stem}-{}.{}", n + 1, ending(output.kind, media_type.as_deref(), &output.url)));
        std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
        saved.push(Saved { path, kind: output.kind });
    }
    Ok(saved)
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
    fn model_ids_are_checked_and_prompts_land_in_the_right_field() {
        assert!(valid_model("fal-ai/flux/schnell") && valid_model("higgsfield-ai/soul/v2/standard"));
        assert!(!valid_model("../secrets") && !valid_model("a b") && !valid_model("/root") && !valid_model("x?y=1"));
        assert_eq!(input_for(Kind::Audio, "xai/tts/v1", "hi", None), json!({"text": "hi"}));
        assert_eq!(input_for(Kind::Video, "fal-ai/veo3.1/fast", "a cat", Some(&json!({"duration": "4s"}))), json!({"prompt": "a cat", "duration": "4s"}));
    }
}
