//! Signing in to GitHub the way other apps do: a GitHub App and its device flow. The person is shown a short code and
//! enters it at github.com/login/device; this polls until they have. No client secret is involved, so none ships in
//! the app. Tokens go where other connection secrets go and are sent only to GitHub.
//!
//! The app's client id is the "Vivianne-harness" GitHub App's, built in (it is public: every sign-in shows it in its
//! address). `VIV_GITHUB_CLIENT_ID` replaces it, for trying another App.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::secrets;

/// Renewing, keeping and removing the sign-in never overlap.
static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const SAVED: &str = "github-login";
const DEVICE_URL: &str = "https://github.com/login/device/code";
const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const USER_URL: &str = "https://api.github.com/user";
/// Never wait longer than this for the person, whatever GitHub says.
const MOST_WAIT: u64 = 900;

/// What GitHub gave for one sign-in. Stays here: the window is only ever given `Shown`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Device {
    user_code: String,
    verification_uri: String,
    device_code: String,
    interval: u64,
    expires_in: u64,
}

/// What the person is shown while they sign in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub user_code: String,
    pub verification_uri: String,
}

/// The sign-in in progress, and which one it is: starting another or cancelling bumps the number, and a wait that finds
/// its number gone stops.
static FLOW: std::sync::Mutex<(u64, Option<Device>)> = std::sync::Mutex::new((0, None));

fn flow() -> std::sync::MutexGuard<'static, (u64, Option<Device>)> {
    FLOW.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Stops the sign-in being waited for, if any.
pub fn cancel() {
    let mut f = flow();
    f.0 += 1;
    f.1 = None;
}

/// The Vivianne-harness GitHub App's client id. Not a secret.
const CLIENT_ID: &str = "Iv23liPTDYISiOTp5FYB";

/// The client id: the one in `VIV_GITHUB_CLIENT_ID` if set, else the built-in one.
#[must_use]
pub fn client_id() -> Option<String> {
    std::env::var("VIV_GITHUB_CLIENT_ID")
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .or_else(|| Some(CLIENT_ID.to_owned()))
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("Vivianne")
        .build()
        .unwrap_or_default()
}

async fn post(url: &str, body: &Value) -> Result<Value, String> {
    let answer = client()
        .post(url)
        .header("Accept", "application/json")
        .json(body)
        .send()
        .await
        .map_err(|_| "GitHub could not be reached.".to_owned())?;
    answer
        .json::<Value>()
        .await
        .map_err(|_| "GitHub answered with something unreadable.".to_owned())
}

/// Asks GitHub for a code to show.
pub async fn begin() -> Result<Shown, String> {
    let id = client_id().ok_or("GitHub sign-in is not set up in this build.")?;
    let said = post(DEVICE_URL, &json!({"client_id": id})).await?;
    if let Some(error) = said.get("error_description").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    let device: Device =
        serde_json::from_value(said).map_err(|_| "GitHub did not give a code.".to_owned())?;
    let shown = Shown {
        user_code: device.user_code.clone(),
        verification_uri: device.verification_uri.clone(),
    };
    let mut f = flow();
    f.0 += 1;
    f.1 = Some(device);
    Ok(shown)
}

/// How a poll answered.
#[derive(Debug, PartialEq, Eq)]
enum Poll {
    Token(Box<Stored>),
    Wait,
    Slower,
    Failed(String),
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Stored {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    /// Seconds since 1970 when the access token stops working; none if it does not expire.
    #[serde(default)]
    expires_at: Option<u64>,
    #[serde(default)]
    login: String,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What GitHub's answer to a poll means.
fn read_poll(said: &Value) -> Poll {
    if let Some(token) = said.get("access_token").and_then(Value::as_str) {
        return Poll::Token(Box::new(Stored {
            access_token: token.to_owned(),
            refresh_token: said
                .get("refresh_token")
                .and_then(Value::as_str)
                .map(str::to_owned),
            expires_at: said
                .get("expires_in")
                .and_then(Value::as_u64)
                .map(|s| now() + s),
            login: String::new(),
        }));
    }
    match said.get("error").and_then(Value::as_str) {
        Some("authorization_pending") => Poll::Wait,
        Some("slow_down") => Poll::Slower,
        Some("expired_token") => Poll::Failed("The code ran out. Start again.".to_owned()),
        Some("access_denied") => Poll::Failed("Signing in was cancelled on GitHub.".to_owned()),
        Some(other) => Poll::Failed(
            said.get("error_description")
                .and_then(Value::as_str)
                .unwrap_or(other)
                .to_owned(),
        ),
        None => Poll::Failed("GitHub answered with something unexpected.".to_owned()),
    }
}

/// Waits for the person to approve the code, then keeps the tokens. The account's login name.
pub async fn finish() -> Result<String, String> {
    let id = client_id().ok_or("GitHub sign-in is not set up in this build.")?;
    let (mine, device) = {
        let f = flow();
        (f.0, f.1.clone().ok_or("There is no sign-in to wait for.")?)
    };
    let cancelled = || flow().0 != mine;
    let mut every = device.interval.clamp(5, 60);
    let deadline = now() + device.expires_in.min(MOST_WAIT);
    let mut stored = loop {
        let left = deadline.saturating_sub(now());
        if left == 0 {
            return Err("The code ran out. Start again.".to_owned());
        }
        tokio::time::sleep(Duration::from_secs(every.min(left))).await;
        if cancelled() {
            return Err("Signing in was cancelled.".to_owned());
        }
        let said = post(
            TOKEN_URL,
            &json!({
                "client_id": id,
                "device_code": device.device_code,
                "grant_type": "urn:ietf:params:oauth:grant-type:device_code",
            }),
        )
        .await?;
        match read_poll(&said) {
            Poll::Token(stored) => break *stored,
            Poll::Wait => {}
            Poll::Slower => every += 5,
            Poll::Failed(why) => return Err(why),
        }
    };
    let me = client()
        .get(USER_URL)
        .bearer_auth(&stored.access_token)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| "GitHub could not be reached.".to_owned())?
        .json::<Value>()
        .await
        .map_err(|_| "GitHub did not say who signed in.".to_owned())?;
    stored.login = me
        .get("login")
        .and_then(Value::as_str)
        .unwrap_or("GitHub")
        .to_owned();
    let login = stored.login.clone();
    let _one_at_a_time = LOCK.lock().await;
    if cancelled() {
        return Err("Signing in was cancelled.".to_owned());
    }
    secrets::set(SAVED, &json!(stored)).await?;
    cancel();
    Ok(login)
}

/// An access token about to stop working is replaced a little before, so a request never carries a dead one.
const REFRESH_BEFORE: u64 = 120;

fn expiring(stored: &Stored, at: u64) -> bool {
    stored
        .expires_at
        .is_some_and(|end| at + REFRESH_BEFORE >= end)
}

/// A token to call GitHub with as the signed-in person: the kept one, renewed first when it is about to run out.
/// `None` when nobody is signed in or the renewal was refused (signing in again is then the way).
pub async fn access_token() -> Option<String> {
    // One renewal at a time: GitHub rotates the refresh token, so a second concurrent use of the old one is refused, and
    // a sign-out or a new sign-in in the middle must not be overwritten by a stale write.
    let _one_at_a_time = LOCK.lock().await;
    let mut kept: Stored = serde_json::from_value(secrets::get(SAVED).await?).ok()?;
    if !expiring(&kept, now()) {
        return Some(kept.access_token);
    }
    let id = client_id()?;
    let refresh = kept.refresh_token.clone()?;
    let said = post(
        TOKEN_URL,
        &json!({"client_id": id, "grant_type": "refresh_token", "refresh_token": refresh}),
    )
    .await
    .ok()?;
    let renewed = match read_poll(&said) {
        Poll::Token(renewed) => renewed,
        Poll::Failed(_) => {
            // GitHub refused the refresh (revoked, or used already): this sign-in is over, not just late.
            let _ = secrets::delete(SAVED).await;
            return None;
        }
        Poll::Wait | Poll::Slower => return None,
    };
    kept.access_token = renewed.access_token;
    // GitHub rotates the refresh token: the new one replaces the old.
    kept.refresh_token = renewed.refresh_token.or(kept.refresh_token);
    kept.expires_at = renewed.expires_at;
    let token = kept.access_token.clone();
    // The old refresh token is dead now, so the new one is worth keeping; if it cannot be kept, this token still works.
    if let Err(why) = secrets::set(SAVED, &json!(kept)).await {
        log::warn!("github sign-in: could not keep the renewed token ({why})");
    }
    Some(token)
}

/// Who is signed in to GitHub, if anyone.
pub async fn account() -> Option<String> {
    let kept: Stored = serde_json::from_value(secrets::get(SAVED).await?).ok()?;
    Some(kept.login)
}

pub async fn sign_out() -> Result<(), String> {
    let _one_at_a_time = LOCK.lock().await;
    secrets::delete(SAVED)
        .await
        .map_err(|_| "The sign-in could not be removed from this computer's keychain.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_poll_is_read_as_a_token_a_wait_or_a_reason() {
        let token =
            read_poll(&json!({"access_token": "a", "refresh_token": "r", "expires_in": 28800}));
        assert!(
            matches!(&token, Poll::Token(s) if s.access_token == "a" && s.refresh_token.as_deref() == Some("r") && s.expires_at.is_some())
        );
        assert_eq!(
            read_poll(&json!({"error": "authorization_pending"})),
            Poll::Wait
        );
        assert_eq!(read_poll(&json!({"error": "slow_down"})), Poll::Slower);
        assert!(
            matches!(read_poll(&json!({"error": "expired_token"})), Poll::Failed(w) if w.contains("ran out"))
        );
        assert!(
            matches!(read_poll(&json!({"error": "access_denied"})), Poll::Failed(w) if w.contains("cancelled"))
        );
        assert!(matches!(read_poll(&json!({})), Poll::Failed(_)));
    }

    #[test]
    fn a_token_is_renewed_shortly_before_it_runs_out_and_never_when_it_does_not_expire() {
        let token = |expires_at| Stored {
            access_token: "a".into(),
            refresh_token: None,
            expires_at,
            login: String::new(),
        };
        assert!(!expiring(&token(None), 1_000));
        assert!(!expiring(&token(Some(2_000)), 1_000));
        assert!(expiring(&token(Some(1_100)), 1_000));
        assert!(expiring(&token(Some(900)), 1_000));
    }

    #[tokio::test]
    async fn waiting_with_no_sign_in_started_or_after_cancelling_is_an_error_not_a_hang() {
        cancel();
        assert!(finish().await.is_err());
    }

    #[test]
    fn a_token_that_does_not_expire_has_no_end() {
        assert!(
            matches!(read_poll(&json!({"access_token": "a"})), Poll::Token(s) if s.expires_at.is_none())
        );
    }
}
