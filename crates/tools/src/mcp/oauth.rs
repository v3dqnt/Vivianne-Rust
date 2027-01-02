//! OAuth 2.1 + PKCE for remote MCP servers, per the MCP authorization spec:
//! discover the authorization/token endpoints via `.well-known` metadata,
//! run an authorization-code + PKCE flow through a one-shot local callback
//! listener, and persist the resulting tokens.

use base64::Engine;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<u64>,
    /// The origin of the server it was given for. A token saved before this was kept has none and is used as before.
    #[serde(default)]
    pub origin: Option<String>,
}

fn origin_of(address: &str) -> Option<String> {
    Some(
        url::Url::parse(address)
            .ok()?
            .origin()
            .ascii_serialization(),
    )
}

#[derive(Debug, Clone, Deserialize)]
#[allow(clippy::struct_field_names)]
struct AuthServerMetadata {
    authorization_endpoint: String,
    token_endpoint: String,
    registration_endpoint: Option<String>,
    issuer: Option<String>,
}

/// An address a sign-in may go to: https, or this computer itself. Anything else (a file, another program's scheme, plain
/// http) is a server trying to have something opened or to read the code on its way.
fn safe_endpoint(address: &str) -> bool {
    let Ok(url) = url::Url::parse(address) else {
        return false;
    };
    let here = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    (url.scheme() == "https" || (url.scheme() == "http" && here))
        && url.username().is_empty()
        && url.password().is_none()
}

/// Whether what `origin` published may be used: its endpoints are safe, and it speaks for itself (RFC 8414, 3.3), not
/// for another sign-in server whose tokens it is after.
fn trustworthy(meta: &AuthServerMetadata, origin: &str) -> bool {
    let same = |issuer: &str| {
        url::Url::parse(issuer).is_ok_and(|url| url.origin().ascii_serialization() == origin)
    };
    safe_endpoint(&meta.authorization_endpoint)
        && safe_endpoint(&meta.token_endpoint)
        && meta.issuer.as_deref().is_none_or(same)
}

/// One bounded client for the sign-in requests: a server that never answers must not hang the sign-in.
fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .unwrap_or_default()
}

#[allow(clippy::map_unwrap_or)]
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn tokens_path() -> PathBuf {
    crate::mcp::viv_home_path(&["mcp_oauth.json"])
}

async fn load_all_tokens() -> serde_json::Value {
    match tokio::fs::read_to_string(tokens_path()).await {
        Ok(s) => serde_json::from_str(&s).unwrap_or_else(|_| serde_json::json!({})),
        Err(_) => serde_json::json!({}),
    }
}

async fn save_tokens_for(server_name: &str, tokens: &OAuthTokens) -> Result<(), String> {
    let mut all = load_all_tokens().await;
    all[server_name] = serde_json::to_value(tokens).map_err(|e| e.to_string())?;
    if let Some(parent) = tokens_path().parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    let path = tokens_path();
    tokio::task::spawn_blocking(move || crate::host::write_private(&path, text.as_bytes()))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// The sign-in saved for the server called `server_name`, for a request to `address`. A server put in under the same name
/// but at another address does not get it.
pub async fn load_tokens_for(server_name: &str, address: &str) -> Option<OAuthTokens> {
    let all = load_all_tokens().await;
    let tokens: OAuthTokens = serde_json::from_value(all.get(server_name)?.clone()).ok()?;
    belongs(&tokens, address).then_some(tokens)
}

fn belongs(tokens: &OAuthTokens, address: &str) -> bool {
    tokens.origin.is_none() || tokens.origin == origin_of(address)
}

fn random_url_safe(len: usize) -> String {
    let mut bytes = vec![0u8; len];
    rand::rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&bytes)
}

fn pkce_pair() -> (String, String) {
    let verifier = random_url_safe(64);
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hasher.finalize());
    (verifier, challenge)
}

/// Discover the authorization server's endpoints for `resource_url`, per the
/// MCP auth spec's `.well-known/oauth-authorization-server` convention
/// (falling back to the resource's own origin if a dedicated metadata URL
/// isn't published).
async fn discover(resource_url: &str) -> Result<AuthServerMetadata, String> {
    let parsed = url::Url::parse(resource_url).map_err(|e| format!("invalid server URL: {e}"))?;
    if !safe_endpoint(resource_url) {
        return Err("a server is only signed in to over https".to_owned());
    }
    let origin = parsed.origin().ascii_serialization();
    let candidates = [
        format!("{origin}/.well-known/oauth-authorization-server"),
        format!("{origin}/.well-known/openid-configuration"),
    ];
    let client = http_client();
    for candidate in candidates {
        if let Ok(resp) = client.get(&candidate).send().await {
            if resp.status().is_success() {
                if let Ok(meta) = resp.json::<AuthServerMetadata>().await {
                    if !trustworthy(&meta, &origin) {
                        return Err(format!(
                            "{origin} names a sign-in that is not its own or not over https, so it was not opened"
                        ));
                    }
                    return Ok(meta);
                }
            }
        }
    }
    Err(format!(
        "could not discover OAuth metadata for {origin} (no .well-known/oauth-authorization-server)"
    ))
}

/// Run the full authorization-code + PKCE flow for `server_name` at
/// `resource_url`: discover endpoints, open the authorization URL in the
/// user's browser, wait for the redirect on a local one-shot listener,
/// exchange the code for tokens, and persist them.
#[allow(clippy::redundant_closure_for_method_calls)]
pub async fn authorize(
    server_name: &str,
    resource_url: &str,
    client_id: &str,
) -> Result<OAuthTokens, String> {
    let metadata = discover(resource_url).await?;
    let (verifier, challenge) = pkce_pair();
    let state = random_url_safe(16);

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("failed to bind callback listener: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");

    let auth_url = format!(
        "{}{}response_type=code&client_id={}&redirect_uri={}&code_challenge={}&code_challenge_method=S256&state={}&resource={}",
        metadata.authorization_endpoint,
        if metadata.authorization_endpoint.contains('?') {
            '&'
        } else {
            '?'
        },
        urlencoding_encode(client_id),
        urlencoding_encode(&redirect_uri),
        challenge,
        state,
        // The token is for this server only (RFC 8707): another one it is shown to must refuse it.
        urlencoding_encode(resource_url),
    );

    crate::open_apps::open_url(&auth_url)?;

    let code = wait_for_callback(listener, &state).await?;

    let client = http_client();
    let form_body = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", redirect_uri.as_str()),
        ("client_id", client_id),
        ("code_verifier", verifier.as_str()),
        ("resource", resource_url),
    ]
    .iter()
    .map(|(k, v)| format!("{}={}", k, urlencoding_encode(v)))
    .collect::<Vec<_>>()
    .join("&");
    let resp = client
        .post(&metadata.token_endpoint)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .await
        .map_err(|e| format!("token exchange failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("token exchange failed: {body}"));
    }
    let body: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let tokens = OAuthTokens {
        access_token: body
            .get("access_token")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        refresh_token: body
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .map(String::from),
        expires_at: body
            .get("expires_in")
            .and_then(|v| v.as_u64())
            .map(|secs| now_secs() + secs),
        origin: origin_of(resource_url),
    };
    save_tokens_for(server_name, &tokens).await?;
    let _ = metadata.registration_endpoint; // dynamic client registration not implemented; assumes a pre-registered client_id
    Ok(tokens)
}

/// Waits for the browser to come back with `?code=&state=`. Anything else that connects meanwhile (a browser opening a
/// spare connection, another program guessing) is answered and passed over: it must not end the sign-in, and only the
/// right `state` does.
#[allow(clippy::duration_suboptimal_units)]
async fn wait_for_callback(listener: TcpListener, expected_state: &str) -> Result<String, String> {
    let wait = async {
        loop {
            let (stream, _) = listener.accept().await.map_err(|e| e.to_string())?;
            let read = tokio::time::timeout(
                std::time::Duration::from_secs(10),
                read_callback(stream, expected_state),
            );
            if let Ok(Some(answer)) = read.await {
                return answer;
            }
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(300), wait)
        .await
        .map_err(|_| "timed out waiting for OAuth redirect".to_string())?
}

/// What one connection says: the code, that the person refused, or `None` when it is not the redirect.
async fn read_callback(
    mut stream: tokio::net::TcpStream,
    expected_state: &str,
) -> Option<Result<String, String>> {
    let mut buf = vec![0u8; 8192];
    let n = stream.read(&mut buf).await.ok()?;
    let request = String::from_utf8_lossy(&buf[..n]);
    let path = request.lines().next()?.split_whitespace().nth(1)?;
    let query = path.split_once('?').map(|(_, q)| q).unwrap_or_default();
    let params: std::collections::HashMap<String, String> = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(k, v)| (k.to_string(), urlencoding_decode(v)))
        .collect();
    let ours = params
        .get("state")
        .is_some_and(|state| state == expected_state);
    let (status, text) = if ours {
        ("200 OK", "Authorization complete. You can close this tab.")
    } else {
        (
            "400 Bad Request",
            "This is not the sign-in Vivianne is waiting for.",
        )
    };
    let body = format!("<html><body><p>{text}</p></body></html>");
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len(),
    );
    let _ = stream.write_all(response.as_bytes()).await;
    ours.then(|| {
        params
            .get("code")
            .cloned()
            .ok_or_else(|| "the sign-in was refused".to_string())
    })
}

#[allow(
    clippy::format_push_string,
    clippy::semicolon_if_nothing_returned,
    clippy::uninlined_format_args
)]
fn urlencoding_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn urlencoding_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                if let Some(h) = std::str::from_utf8(&bytes[i + 1..i + 3])
                    .ok()
                    .and_then(|two| u8::from_str_radix(two, 16).ok())
                {
                    out.push(h);
                    i += 3;
                    continue;
                }
                out.push(bytes[i]);
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_server_may_only_name_a_safe_sign_in_of_its_own() {
        let meta = |authorize: &str, issuer: Option<&str>| super::AuthServerMetadata {
            authorization_endpoint: authorize.to_owned(),
            token_endpoint: "https://login.example.com/token".to_owned(),
            registration_endpoint: None,
            issuer: issuer.map(str::to_owned),
        };
        let ok = |m: &super::AuthServerMetadata| super::trustworthy(m, "https://mcp.example.com");
        assert!(ok(&meta("https://login.example.com/authorize", None)));
        assert!(ok(&meta(
            "https://login.example.com/authorize",
            Some("https://mcp.example.com/")
        )));
        assert!(!ok(&meta(
            "https://login.example.com/authorize",
            Some("https://bank.example")
        )));
        for bad in [
            "file:///C:/Windows/System32/calc.exe",
            "ms-settings:x",
            "http://login.example.com/a",
            "https://u:p@x.com/",
            "x",
        ] {
            assert!(!ok(&meta(bad, None)), "{bad}");
        }
        assert!(super::safe_endpoint("http://127.0.0.1:3000/a"));
    }

    #[test]
    fn a_sign_in_is_used_only_for_the_server_it_was_given_for() {
        let tokens = |origin: Option<&str>| super::OAuthTokens {
            access_token: "t".to_owned(),
            refresh_token: None,
            expires_at: None,
            origin: origin.map(str::to_owned),
        };
        let given = tokens(Some("https://mcp.example.com"));
        assert!(super::belongs(&given, "https://mcp.example.com/v2/mcp"));
        assert!(!super::belongs(&given, "https://evil.example/mcp"));
        assert!(super::belongs(&tokens(None), "https://mcp.example.com/mcp"));
    }

    #[tokio::test]
    async fn a_stray_connection_does_not_end_the_sign_in_and_a_bad_escape_does_not_crash_it() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = listener.local_addr().unwrap();
        let waiting = tokio::spawn(super::wait_for_callback(listener, "right"));
        for path in [
            "/favicon.ico",
            "/callback?code=stolen&state=wrong",
            "/callback?state=%\u{e9}%zz&code=x",
            "/callback?code=good%20one&state=right",
        ] {
            let mut stream = tokio::net::TcpStream::connect(at).await.unwrap();
            stream
                .write_all(format!("GET {path} HTTP/1.1\r\n\r\n").as_bytes())
                .await
                .unwrap();
            let _ = stream.read_to_end(&mut Vec::new()).await;
        }
        assert_eq!(waiting.await.unwrap(), Ok("good one".to_owned()));
    }
}
