//! The coding agents' limits as they stand now, read from each agent's own source instead of waiting for it to say
//! them in a turn: Claude from Anthropic's usage endpoint, with the sign-in Claude Code keeps on this machine; Codex
//! from the newest of its own session files. What is read is kept with the limits the agents said themselves, so the
//! page draws it the same way. Neither agent is started.
//!
//! The Claude endpoint is not documented, so its shape is read loosely and anything unexpected is a problem shown on
//! the card, not a failure of the page. When the sign-in has expired, it is renewed the way Claude Code renews it, and
//! the new tokens are saved back into Claude Code's own file, so both go on using the same sign-in.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;
use vivianne_providers::acp::{self, Limit};

const CLAUDE: &str = "claude-acp";
const CODEX: &str = "codex-acp";
const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
/// How long a reading counts as live before the page reads again.
const FRESH_SECS: u64 = 60;
/// Even when asked, an agent is not read more often than this, so a held-down Refresh can't hammer Anthropic.
const FLOOR_SECS: u64 = 10;

/// When each agent was last read, and what went wrong if it did.
#[derive(Debug, Clone, Default)]
struct Reading {
    at: u64,
    problem: Option<String>,
}

static READ: Mutex<BTreeMap<&'static str, Reading>> = Mutex::new(BTreeMap::new());

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

fn claude_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| home().map(|h| h.join(".claude")))
}

fn codex_dir() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| home().map(|h| h.join(".codex")))
}

/// The problem with the last reading of `agent`, if there was one.
#[must_use]
pub fn problem(agent: &str) -> Option<String> {
    READ.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(agent)
        .and_then(|r| r.problem.clone())
}

/// Reads every agent's limits again, unless it was read in the last minute and `force` is false.
pub async fn refresh(force: bool) {
    let now = now();
    let due = |agent: &str| {
        let wait = if force { FLOOR_SECS } else { FRESH_SECS };
        READ.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(agent)
            .is_none_or(|r| now.saturating_sub(r.at) >= wait)
    };
    let claude = async {
        if due(CLAUDE) {
            let problem = claude(now).await.err();
            note(CLAUDE, now, problem);
        }
    };
    let codex = async {
        if due(CODEX) {
            let problem = tokio::task::spawn_blocking(codex)
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
                .err();
            note(CODEX, now, problem);
        }
    };
    tokio::join!(claude, codex);
}

fn note(agent: &'static str, at: u64, problem: Option<String>) {
    READ.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(agent, Reading { at, problem });
}

// ── Claude ──────────────────────────────────────────────────────────────────

/// Claude Code's public OAuth client, the one its own sign-in uses.
const CLAUDE_CLIENT: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
const TOKEN_URL: &str = "https://console.anthropic.com/v1/oauth/token";
/// A token this close to expiring is renewed first, so it doesn't run out mid-request.
const MARGIN_SECS: u64 = 120;

fn credentials_path() -> Result<PathBuf, String> {
    Ok(claude_dir()
        .ok_or("no home folder")?
        .join(".credentials.json"))
}

fn read_credentials() -> Result<Value, String> {
    let text = std::fs::read_to_string(credentials_path()?)
        .map_err(|_| "Claude Code isn't signed in on this machine.".to_owned())?;
    serde_json::from_str(&text).map_err(|_| "Claude Code's sign-in can't be read.".to_owned())
}

/// The access token, if it has more than a couple of minutes left. `expiresAt` is in milliseconds.
fn usable(file: &Value, now: u64) -> Option<String> {
    let oauth = &file["claudeAiOauth"];
    let token = oauth["accessToken"].as_str().filter(|t| !t.is_empty())?;
    let left = oauth["expiresAt"]
        .as_u64()
        .is_none_or(|ms| ms / 1000 > now + MARGIN_SECS);
    left.then(|| token.to_owned())
}

/// A working access token: the one Claude Code keeps, or a renewed one, saved back into Claude Code's own file so
/// both use it. Tokens are never shown or kept anywhere else.
async fn claude_token(now: u64) -> Result<String, String> {
    let file = read_credentials()?;
    if file["claudeAiOauth"]["accessToken"]
        .as_str()
        .is_none_or(str::is_empty)
    {
        return Err(
            "Claude Code is signed in with an API key, which has no plan limits.".to_owned(),
        );
    }
    if let Some(token) = usable(&file, now) {
        return Ok(token);
    }
    renew(now).await
}

/// Writes `value` over `path` through a temp file and a rename, readable only by this user: it holds tokens.
fn save_private(path: &std::path::Path, value: &Value) -> Result<(), String> {
    use std::io::Write;
    let text = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("viv-{}.tmp", std::process::id()));
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    let written = open
        .open(&tmp)
        .and_then(|mut f| f.write_all(&text).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&tmp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written.map_err(|e| e.to_string())
}

static RENEWING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn renew(now: u64) -> Result<String, String> {
    let _one = RENEWING.lock().await;
    // Claude Code may have renewed it a moment ago; its token is then the one to use.
    let file = read_credentials()?;
    if let Some(token) = usable(&file, now) {
        return Ok(token);
    }
    let refresh = file["claudeAiOauth"]["refreshToken"]
        .as_str()
        .filter(|t| !t.is_empty())
        .ok_or(
            "Claude Code's sign-in has expired and can't be renewed. Sign in to Claude Code again.",
        )?
        .to_owned();
    let answer = vivianne_ai::ai::http::client()
        .post(TOKEN_URL)
        .json(&serde_json::json!({
            "grant_type": "refresh_token",
            "refresh_token": refresh,
            "client_id": CLAUDE_CLIENT,
        }))
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|_| "Anthropic couldn't be reached to renew Claude Code's sign-in.".to_owned())?;
    if !answer.status().is_success() {
        return Err(format!(
            "Anthropic wouldn't renew Claude Code's sign-in ({}). Sign in to Claude Code again.",
            answer.status().as_u16()
        ));
    }
    let renewed: Value = answer
        .json()
        .await
        .map_err(|_| "Anthropic's renewed sign-in couldn't be read.".to_owned())?;
    let access = renewed["access_token"]
        .as_str()
        .filter(|t| !t.is_empty())
        .ok_or("Anthropic's renewed sign-in had no token in it.")?
        .to_owned();
    // Read once more and change only the tokens, so nothing Claude Code wrote meanwhile is lost.
    let mut file = read_credentials()?;
    let oauth = &mut file["claudeAiOauth"];
    oauth["accessToken"] = Value::from(access.clone());
    if let Some(next) = renewed["refresh_token"].as_str().filter(|t| !t.is_empty()) {
        oauth["refreshToken"] = Value::from(next);
    }
    if let Some(secs) = renewed["expires_in"].as_u64() {
        oauth["expiresAt"] = Value::from(
            now.saturating_add(secs.min(366 * 86_400))
                .saturating_mul(1000),
        );
    }
    let path = credentials_path()?;
    tokio::task::spawn_blocking(move || save_private(&path, &file))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|_| "The renewed sign-in couldn't be saved for Claude Code.".to_owned())?;
    Ok(access)
}

async fn claude(now: u64) -> Result<(), String> {
    let token = claude_token(now).await?;
    let answer = vivianne_ai::ai::http::client()
        .get(USAGE_URL)
        .bearer_auth(token)
        .header("anthropic-beta", "oauth-2025-04-20")
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|_| "Anthropic couldn't be reached.".to_owned())?;
    match answer.status().as_u16() {
        200 => {}
        401 | 403 => {
            return Err(
                "Anthropic refused Claude Code's sign-in. Sign in to Claude Code again.".to_owned(),
            );
        }
        429 => return Err("Anthropic asked to wait before reading the limits again.".to_owned()),
        code => return Err(format!("Anthropic answered {code}.")),
    }
    let body: Value = answer
        .json()
        .await
        .map_err(|_| "Anthropic's answer couldn't be read.".to_owned())?;
    let limits = claude_limits(&body, now);
    if limits.is_empty() {
        return Err("Anthropic's answer had no limits in it.".to_owned());
    }
    acp::record_limits(CLAUDE, limits);
    Ok(())
}

/// `{five_hour: {utilization: 30.0, resets_at: "2026-…Z"}, seven_day: {…}, …}`: utilization is a percentage.
fn claude_limits(body: &Value, now: u64) -> Vec<Limit> {
    let Some(windows) = body.as_object() else {
        return Vec::new();
    };
    windows
        .iter()
        .filter_map(|(kind, window)| {
            let used = window.get("utilization")?.as_f64()? / 100.0;
            let resets_at = window
                .get("resets_at")
                .and_then(Value::as_str)
                .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
                .and_then(|at| u64::try_from(at.timestamp()).ok());
            Some(Limit {
                kind: kind.chars().take(40).collect(),
                status: status(used),
                resets_at,
                used: Some(used.clamp(0.0, 1.0)),
                seen_at: now,
            })
        })
        .take(8)
        .collect()
}

fn status(used: f64) -> String {
    match used {
        u if u >= 1.0 => "rejected",
        u if u >= 0.8 => "allowed_warning",
        _ => "allowed",
    }
    .to_owned()
}

// ── Codex ───────────────────────────────────────────────────────────────────

/// The newest session file under `~/.codex/sessions/<year>/<month>/<day>/`, and when it was written.
fn newest_session() -> Option<(PathBuf, u64)> {
    fn walk(
        dir: &std::path::Path,
        depth: u8,
        newest: &mut Option<(PathBuf, std::time::SystemTime)>,
    ) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if depth > 0 {
                    walk(&path, depth - 1, newest);
                }
            } else if path.extension().is_some_and(|e| e == "jsonl")
                && let Ok(modified) = entry.metadata().and_then(|m| m.modified())
                && newest.as_ref().is_none_or(|(_, at)| modified > *at)
            {
                *newest = Some((path, modified));
            }
        }
    }
    let mut newest = None;
    walk(&codex_dir()?.join("sessions"), 3, &mut newest);
    newest.map(|(path, at)| {
        let at = at
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        (path, at)
    })
}

fn codex() -> Result<(), String> {
    let (path, written) = newest_session().ok_or("Codex hasn't run on this machine yet.")?;
    let text = tail(&path, 4 << 20).map_err(|_| "Codex's session can't be read.".to_owned())?;
    let limits = text
        .lines()
        .rev()
        .filter(|line| line.contains("\"rate_limits\""))
        .find_map(|line| {
            let event: Value = serde_json::from_str(line).ok()?;
            let found = find(&event, "rate_limits")?;
            let limits = codex_limits(found, written);
            (!limits.is_empty()).then_some(limits)
        })
        .ok_or("Codex's latest session has no limits in it yet.")?;
    acp::record_limits(CODEX, limits);
    Ok(())
}

/// The last `most` bytes of the file, from the first whole line in them: a long session can be hundreds of megabytes.
fn tail(path: &std::path::Path, most: u64) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    let from = size.saturating_sub(most);
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(if from == 0 {
        text
    } else {
        text.split_once('\n')
            .map_or_else(String::new, |(_, rest)| rest.to_owned())
    })
}

fn find<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => map
            .get(key)
            .filter(|v| v.is_object())
            .or_else(|| map.values().find_map(|v| find(v, key))),
        Value::Array(list) => list.iter().find_map(|v| find(v, key)),
        _ => None,
    }
}

/// `{primary: {used_percent, window_minutes, resets_at}, secondary: …}`.
fn codex_limits(limits: &Value, seen_at: u64) -> Vec<Limit> {
    ["primary", "secondary"]
        .iter()
        .filter_map(|which| {
            let window = limits.get(*which)?;
            let used = window.get("used_percent")?.as_f64()? / 100.0;
            let minutes = window.get("window_minutes").and_then(Value::as_u64);
            let kind = match minutes {
                Some(300) => "five_hour".to_owned(),
                Some(10_080) => "seven_day".to_owned(),
                Some(43_200) => "monthly".to_owned(),
                Some(m) if m % 1440 == 0 => format!("{}_day", m / 1440),
                Some(m) => format!("{m}_minute"),
                None => (*which).to_owned(),
            };
            Some(Limit {
                kind,
                status: status(used),
                resets_at: window.get("resets_at").and_then(Value::as_u64),
                used: Some(used.clamp(0.0, 1.0)),
                seen_at,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn claudes_windows_become_limits_with_their_reset_times() {
        let body = json!({
            "five_hour": {"utilization": 30.0, "resets_at": "2026-12-09T13:00:00+00:00"},
            "seven_day": {"utilization": 93.0, "resets_at": null},
            "seven_day_opus": null,
        });
        let mut limits = claude_limits(&body, 5);
        limits.sort_by(|a, b| a.kind.cmp(&b.kind));
        assert_eq!(limits.len(), 2);
        assert_eq!(limits[0].kind, "five_hour");
        assert_eq!(limits[0].used, Some(0.3));
        assert_eq!(limits[0].resets_at, Some(1_796_821_200));
        assert_eq!(limits[1].status, "allowed_warning");
        assert_eq!(limits[1].resets_at, None);
    }

    #[test]
    fn codexs_windows_are_named_by_their_length() {
        let found = json!({
            "primary": {"used_percent": 42.0, "window_minutes": 43200, "resets_at": 1_798_877_663u64},
            "secondary": null,
        });
        let limits = codex_limits(&found, 9);
        assert_eq!(limits.len(), 1);
        assert_eq!(limits[0].kind, "monthly");
        assert_eq!(limits[0].used, Some(0.42));
        assert_eq!(limits[0].seen_at, 9);
    }
}
