//! Settings, Updates: asking the release feed whether a newer build exists, downloading it, checking its signature, and
//! opening the installer when the person says so.
//!
//! The feed is the same JSON the earlier app's updater read (`version`, `notes`, `pub_date`, and per platform a `url`
//! and a minisign `signature`), signed with the same key. Nothing is downloaded until the person presses Download,
//! nothing is run until they press Install, and a file whose signature does not match is deleted, never offered.
//!
//! The default feed is `latest-rs.json`, not the old `latest.json`: that one lists installers of the earlier app, and
//! offering one of them as an update to this app would replace it with that app. `updateFeedUrl` in `settings.json`
//! (a user setting only) names another feed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine as _;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};

const DEFAULT_FEED: &str =
    "https://github.com/v3dqnt/vivianne-releases/releases/latest/download/latest-rs.json";
/// Where release files may come from besides the feed's own address.
const DOWNLOADS: &str = "https://github.com/v3dqnt/vivianne-releases/releases/download/";
/// The release key, as the earlier app carried it: the base64 of the `.pub` file.
const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDVDNjNCNUE1MURDRUY4QkEKUldTNitNNGRwYlZqWERmLy9tWTlCSllTM21pU2RPZkwxN3YrRU4xVkdObGFFZlFmRitha1JRaUgK";
const MOST_FEED: usize = 256 * 1024;
const MOST_FILE: u64 = 400 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available,
    Downloading,
    Ready,
    Failed,
}

/// What the page shows. Read it again while something is running: it moves on its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub state: State,
    pub current: String,
    pub latest: String,
    pub notes: String,
    pub date: String,
    pub downloaded: u64,
    pub total: u64,
    /// The verified installer, once `state` is `ready`.
    pub file: String,
    /// Why the last step failed, when `state` is `failed`.
    pub message: String,
}

#[derive(Debug, Clone)]
struct Offer {
    url: String,
    signature: String,
}

#[derive(Default)]
struct Inner {
    status: Status,
    offer: Option<Offer>,
}

static STATE: Mutex<Inner> = Mutex::new(Inner {
    status: Status {
        state: State::Idle,
        current: String::new(),
        latest: String::new(),
        notes: String::new(),
        date: String::new(),
        downloaded: 0,
        total: 0,
        file: String::new(),
        message: String::new(),
    },
    offer: None,
});

fn with<T>(f: impl FnOnce(&mut Inner) -> T) -> T {
    let mut held = STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    f(&mut held)
}

#[derive(Deserialize)]
struct Feed {
    version: String,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    pub_date: Option<String>,
    #[serde(default)]
    platforms: HashMap<String, Platform>,
}

#[derive(Deserialize)]
struct Platform {
    url: String,
    signature: String,
}

/// The running version.
#[must_use]
pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[must_use]
pub fn status() -> Status {
    with(|s| {
        let mut out = s.status.clone();
        current_version().clone_into(&mut out.current);
        out
    })
}

/// The feed's name for this machine, such as `windows-x86_64`.
fn platform_key() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

/// `1.9.1-rc1` as its numbers and what follows the first dash.
fn split_version(text: &str) -> (Vec<u64>, &str) {
    let text = text.trim().trim_start_matches('v');
    let (core, pre) = text.split_once(['-', '+']).unwrap_or((text, ""));
    let nums = core
        .split('.')
        .map(|n| n.parse::<u64>().unwrap_or(0))
        .collect();
    (nums, pre)
}

/// Whether `latest` is a later version than `current`. A release is later than its own pre-releases.
#[must_use]
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (mut a, pre_a) = split_version(latest);
    let (mut b, pre_b) = split_version(current);
    let len = a.len().max(b.len()).max(3);
    a.resize(len, 0);
    b.resize(len, 0);
    match a.cmp(&b) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (pre_a.is_empty(), pre_b.is_empty()) {
            (true, false) => true,
            (false, false) => pre_a > pre_b,
            _ => false,
        },
    }
}

fn origin_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split('/').next().unwrap_or("");
    let scheme = url.split_once("://").map_or("https", |(s, _)| s);
    format!("{scheme}://{host}/")
}

/// Whether a feed or file may be fetched from `url`: https, or http to this machine for trying a feed out. The host
/// is read whole, so `http://localhost.example.com` is not this machine.
fn fetchable(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return false;
    }
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or("").to_owned()
    };
    matches!(
        host.to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "[::1]"
    )
}

fn feed_url(settings: &serde_json::Value) -> String {
    settings
        .get("updateFeedUrl")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .unwrap_or(DEFAULT_FEED)
        .to_owned()
}

fn client(total: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("vivianne")
        .connect_timeout(Duration::from_secs(20))
        .timeout(total)
        .build()
        .map_err(|e| e.to_string())
}

fn fail(message: impl Into<String>) {
    let message = message.into();
    with(|s| {
        s.offer = None;
        s.status.state = State::Failed;
        s.status.message = message;
    });
}

/// Asks the feed. The answer is in [`status`]: current, available, or why not.
pub async fn check() {
    if with(|s| matches!(s.status.state, State::Checking | State::Downloading)) {
        return;
    }
    with(|s| {
        s.status = Status::default();
        s.status.state = State::Checking;
        s.offer = None;
    });
    let url = feed_url(&vivianne_ai::host::read_settings_json().await);
    match fetch_feed(&url).await {
        Ok(feed) => settle(&feed, &url, current_version(), &platform_key()),
        Err(why) => fail(why),
    }
}

async fn fetch_feed(url: &str) -> Result<Feed, String> {
    if !fetchable(url) {
        return Err("The update feed must be an https address.".to_owned());
    }
    let reply = client(Duration::from_secs(30))?
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Couldn't reach the update feed: {e}"))?;
    if reply.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("No update feed is published for this app yet.".to_owned());
    }
    let reply = reply
        .error_for_status()
        .map_err(|e| format!("The update feed said no: {e}"))?;
    let bytes = reply.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() > MOST_FEED {
        return Err("The update feed is larger than it should be.".to_owned());
    }
    serde_json::from_slice(&bytes)
        .map_err(|e| format!("The update feed is not what was expected: {e}"))
}

fn settle(feed: &Feed, feed_url: &str, current: &str, platform: &str) {
    if !is_newer(&feed.version, current) {
        with(|s| {
            s.status = Status {
                state: State::Current,
                latest: feed.version.clone(),
                ..Status::default()
            };
        });
        return;
    }
    let Some(file) = feed.platforms.get(platform) else {
        fail(format!(
            "Version {} is out, but not for this computer ({platform}).",
            feed.version
        ));
        return;
    };
    let origin = origin_of(feed_url);
    if !fetchable(&file.url) || !(file.url.starts_with(DOWNLOADS) || file.url.starts_with(&origin))
    {
        fail(
            "The update points somewhere other than the project's own downloads, so it was not offered.",
        );
        return;
    }
    with(|s| {
        s.status = Status {
            state: State::Available,
            latest: feed.version.clone(),
            notes: feed.notes.clone().unwrap_or_default(),
            date: feed.pub_date.clone().unwrap_or_default(),
            ..Status::default()
        };
        s.offer = Some(Offer {
            url: file.url.clone(),
            signature: file.signature.clone(),
        });
    });
}

fn decode_text(b64: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// Whether `data` carries the release key's signature, given as the feed gives it (the base64 of the `.sig` file).
///
/// # Errors
/// The key or signature cannot be read, or the file does not match.
pub fn verify(data: &[u8], public_key_b64: &str, signature_b64: &str) -> Result<(), String> {
    let key = PublicKey::decode(&decode_text(public_key_b64)?).map_err(|e| e.to_string())?;
    let sig = Signature::decode(&decode_text(signature_b64)?).map_err(|e| e.to_string())?;
    key.verify(data, &sig, true)
        .map_err(|_| "The file does not match its signature.".to_owned())
}

/// [`verify`], and the signature was made for a file of this name: the signer writes `file:<name>` in its trusted
/// comment, and a release's file name carries its version, so an older signed build can't be offered as a newer one.
///
/// # Errors
/// As [`verify`], or the signature names another file.
pub fn verify_named(
    data: &[u8],
    public_key_b64: &str,
    signature_b64: &str,
    name: &str,
) -> Result<(), String> {
    verify(data, public_key_b64, signature_b64)?;
    let sig = Signature::decode(&decode_text(signature_b64)?).map_err(|e| e.to_string())?;
    let comment = sig.trusted_comment();
    match comment
        .split('\t')
        .chain(comment.split(' '))
        .find_map(|part| part.trim().strip_prefix("file:"))
    {
        Some(signed) if signed != name => {
            Err(format!("The signature is for {signed}, not {name}."))
        }
        _ => Ok(()),
    }
}

fn file_name(url: &str) -> Option<String> {
    let last = url.split(['?', '#']).next()?.rsplit('/').next()?;
    let clean: String = last
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .take(120)
        .collect();
    (!clean.is_empty() && !clean.starts_with('.')).then_some(clean)
}

fn folder() -> Result<PathBuf, String> {
    Ok(vivianne_ai::paths::viv_home()?.join("updates"))
}

/// Downloads the offered build and checks its signature. The progress is in [`status`].
pub async fn download() {
    let Some(offer) = with(|s| {
        if s.status.state == State::Available {
            s.status.state = State::Downloading;
            s.status.downloaded = 0;
            s.offer.clone()
        } else {
            None
        }
    }) else {
        return;
    };
    let key = PUBLIC_KEY_IN_USE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let dir = folder();
    match async { fetch_file(&offer, &key, &dir?).await }.await {
        Ok(path) => with(|s| {
            s.status.state = State::Ready;
            s.status.file = path.display().to_string();
        }),
        Err(why) => fail(why),
    }
}

/// The key a download is checked against: the release key, unless a test sets another.
static PUBLIC_KEY_IN_USE: Mutex<String> = Mutex::new(String::new());

#[allow(dead_code)]
#[cfg(test)]
fn use_key_for_test(key: &str) {
    *PUBLIC_KEY_IN_USE.lock().unwrap() = key.to_owned();
}

async fn fetch_file(offer: &Offer, key: &str, dir: &std::path::Path) -> Result<PathBuf, String> {
    let key = if key.is_empty() { PUBLIC_KEY } else { key };
    let name = file_name(&offer.url).ok_or("The update has no usable file name.")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Older downloads go: only the newest one is worth keeping.
    for old in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(old.path());
    }
    let mut reply = client(Duration::from_secs(3600))?
        .get(&offer.url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| format!("The download failed: {e}"))?;
    let total = reply.content_length().unwrap_or(0);
    if total > MOST_FILE {
        return Err("The update is larger than it should be.".to_owned());
    }
    with(|s| s.status.total = total);
    let part = dir.join(format!("{name}.part"));
    let mut data: Vec<u8> = Vec::with_capacity(usize::try_from(total).unwrap_or(0));
    while let Some(chunk) = reply
        .chunk()
        .await
        .map_err(|e| format!("The download failed: {e}"))?
    {
        if data.len() as u64 + chunk.len() as u64 > MOST_FILE {
            return Err("The update is larger than it should be.".to_owned());
        }
        data.extend_from_slice(&chunk);
        let have = data.len() as u64;
        with(|s| s.status.downloaded = have);
    }
    verify_named(&data, key, &offer.signature, &name)?;
    std::fs::write(&part, &data).map_err(|e| e.to_string())?;
    let done = dir.join(&name);
    std::fs::rename(&part, &done).map_err(|e| e.to_string())?;
    Ok(done)
}

/// Opens the verified installer with the system, which runs or mounts it. Nothing else is touched.
///
/// # Errors
/// There is no verified file, or the system could not open it.
pub fn open_installer() -> Result<(), String> {
    let file = with(|s| (s.status.state == State::Ready).then(|| s.status.file.clone()))
        .ok_or("There is no downloaded update to open.")?;
    let path = PathBuf::from(file);
    if !path.is_file() || path.parent() != folder().ok().as_deref() {
        return Err("The downloaded update is gone; download it again.".to_owned());
    }
    let program = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(&path)
        .spawn()
        .map(drop)
        .map_err(|e| format!("Couldn't open the installer: {e}"))
}

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;

#[cfg(test)]
mod fetchable_tests {
    #[test]
    fn only_this_machine_may_be_reached_without_https() {
        for ok in [
            "https://x.example/feed.json",
            "http://localhost/f",
            "http://localhost:8080/f",
            "http://127.0.0.1:1/f",
            "http://[::1]:9/f",
        ] {
            assert!(super::fetchable(ok), "{ok}");
        }
        for bad in [
            "http://localhost.evil.com/f",
            "http://127.0.0.1.evil.com/f",
            "http://localhost@evil.com/f",
            "http://evil.com/f",
            "ftp://localhost/f",
        ] {
            assert!(!super::fetchable(bad), "{bad}");
        }
    }
}
