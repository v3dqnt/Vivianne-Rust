//! One whole request, already read, to its reply: what every host of the service does. `server` is one host; a
//! serverless function is another. The limits, the request id and the log lines are here so that no host can forget them.

use std::sync::Arc;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::api::{self, Request, Response};
use crate::backend::Backend;
use crate::limits::Verdict;
use crate::sessions::{random_hex, token_hash};
use crate::signin::SignIns;

/// The most a request body may be. A host reads no more than this.
pub const MAX_BODY: usize = 64 * 1024;
/// The one larger request: a whole conversation, whose text grows when written as JSON.
pub const MAX_THREAD_BODY: usize = 4 * 1024 * 1024;

const MAX_WORKER_BODY: usize = 1024 * 1024;

/// The most bytes this request's body may be.
#[must_use]
pub fn body_limit(method: &str, path: &str) -> usize {
    let part = path.starts_with("/v1/jobs/") && path.contains("/parts/");
    if method == "PUT" && (part || path.starts_with("/v1/threads/")) {
        MAX_THREAD_BODY
    } else if method == "POST"
        && (path.starts_with("/v1/workers/") || path.starts_with("/v1/memory/"))
    {
        // The list of every model its keys reach; what a computer learned while it was offline.
        MAX_WORKER_BODY
    } else {
        MAX_BODY
    }
}

/// The most a request's query string may be. The longest the service reads is a search of a few hundred characters
/// and a page cursor, so more than this is refused before anything decodes it.
pub const MAX_QUERY: usize = 2 * 1024;

const MINUTE: u64 = 60_000;
const HOUR: u64 = 60 * MINUTE;
/// Every call, from one address.
const PER_ADDRESS: u32 = 240;
/// Signing in, from one address: it asks the provider, and it is the call a guesser would use.
const SIGN_INS_PER_ADDRESS: u32 = 10;
/// The website trades its Clerk session for a token here.
const WEBSITE_SIGN_IN: &str = "/v1/sign-in/session";
/// Where the app asks for an upload address for a picture.
const PICTURE: &str = "/v1/me/picture";
/// Channel tokens, from one address: a person needs one every quarter of an hour.
const TOKENS_PER_ADDRESS: u32 = 30;
/// Every call, with one session.
const PER_SESSION: u32 = 300;
/// Calls that make something new (a project, an invitation, a request, an offer), with one session.
const MAKING_PER_SESSION: u32 = 20;
/// Changes to a person's own page (`PUT /v1/me`), with one session.
const PROFILE_WRITES_PER_SESSION: u32 = 30;
/// Refused sign-ins and unknown tokens from one address, in five minutes, before it is told to wait.
const FAILURES_PER_ADDRESS: u32 = 20;
const FAILURE_WINDOW: u64 = 5 * MINUTE;

/// A request as it came in.
#[derive(Clone, Default)]
pub struct Incoming {
    pub method: String,
    pub path: String,
    pub query: String,
    /// The whole `Authorization` header.
    pub authorization: Option<String>,
    pub idempotency_key: Option<String>,
    /// The `Content-Type` header.
    pub content_type: Option<String>,
    /// Who is asking, as the host knows it: the connection's address, or the one a trusted proxy reports.
    pub client: Option<String>,
    pub body: Vec<u8>,
}

impl std::fmt::Debug for Incoming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Incoming")
            .field("body_bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// A short stand-in for an address or token, for counting and for logs: the same input gives the same text, and the
/// text gives nobody back.
fn short(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes())[..6])
}

/// The path without what identifies anyone: ids and names become `:id` and `:user`.
fn route_label(path: &str) -> String {
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let mut out = Vec::new();
    for (at, segment) in segments.iter().enumerate() {
        let after = at.checked_sub(1).map(|i| segments[i]);
        out.push(match after {
            Some("projects" | "jobs" | "workers" | "devices" | "threads" | "apps") => ":id",
            Some("members" | "join-requests") if at >= 3 => ":user",
            Some("friends") => ":user",
            _ => segment,
        });
    }
    format!("/{}", out.join("/"))
}

fn json_media(content_type: Option<&str>) -> bool {
    content_type
        .and_then(|t| t.split(';').next())
        .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"))
}

/// Calls that make something new, which cost more than reading.
fn makes_something(method: &str, path: &str) -> bool {
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    method == "POST"
        && matches!(
            segments.as_slice(),
            ["v1", "projects" | "friends"]
                | [
                    "v1",
                    "projects",
                    _,
                    "invitations" | "join-requests" | "publish"
                ]
                | ["v1", "projects", _, "owner", "offer"]
                | ["v1", "projects", _, "page", "upload" | "media" | "changes"]
        )
}

/// Changes to the caller's own page: rare for a person, so metered tighter than reading. Asking where to put a picture
/// counts too: it asks the file storage.
fn writes_profile(method: &str, path: &str) -> bool {
    let path = path.trim_end_matches('/');
    (method == "PUT" && path == "/v1/me") || (method == "POST" && path == PICTURE)
}

fn slow_down(wait: u64) -> Response {
    Response {
        status: 429,
        body: json!({ "error": "too many requests; try again shortly", "retry_after": wait }),
    }
}

fn refuse(wait: Verdict) -> Option<Response> {
    match wait {
        Verdict::Allowed => None,
        Verdict::Wait(seconds) => Some(slow_down(seconds)),
    }
}

/// One line on stderr for what an operator watches for: sign-ins, refusals, denials, limits and failures. No token, no
/// address and no name: the address is a short hash, and the route has its ids taken out.
fn log(event: &str, request: &Incoming, status: u16, request_id: &str) {
    let line = json!({
        "event": event,
        "request_id": request_id,
        "status": status,
        "method": request.method,
        "route": route_label(&request.path),
        "client": short(request.client.as_deref().unwrap_or("unknown")),
    });
    eprintln!("viv-hub: {line}");
}

/// The address limits count by: an IPv6 address by its /64 (one home or server usually holds a whole /64, so counting
/// each address alone would let one machine use millions of them), anything else as it is.
fn counted_address(client: &str) -> String {
    match client.trim().parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) if v6.to_ipv4_mapped().is_none() => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
        Ok(std::net::IpAddr::V6(v6)) => v6
            .to_ipv4_mapped()
            .map_or_else(|| client.to_owned(), |v4| v4.to_string()),
        _ => client.to_owned(),
    }
}

/// Whether a bearer has the shape of a token this service hands out (`vivs_` and 64 hex digits). Only those get a
/// count of their own; anything else counts under its address, so made-up tokens can't fill the table.
fn issued_shape(token: &str) -> bool {
    token
        .strip_prefix("vivs_")
        .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What the limits say about this request, before anything else is done with it.
fn limited(sign_ins: &SignIns, now: u64, request: &Incoming) -> Option<Response> {
    let limits = sign_ins.limits();
    let address = counted_address(request.client.as_deref().unwrap_or("unknown"));
    if let Some(done) = refuse(limits.hit(&format!("a:{address}"), PER_ADDRESS, MINUTE, now)) {
        return Some(done);
    }
    let bearer = request
        .authorization
        .as_deref()
        .and_then(|v| v.strip_prefix("Bearer "));
    let signing_in = request.path == "/v1/sign-in" || request.path == WEBSITE_SIGN_IN;
    let token_call = request.path == "/v1/realtime-token";
    // An address that keeps being refused is slowed down for everything that sends credentials.
    if (bearer.is_some() || signing_in)
        && let Some(done) = refuse(limits.over(
            &format!("f:{address}"),
            FAILURES_PER_ADDRESS,
            FAILURE_WINDOW,
            now,
        ))
    {
        return Some(done);
    }
    if signing_in
        && let Some(done) =
            refuse(limits.hit(&format!("i:{address}"), SIGN_INS_PER_ADDRESS, MINUTE, now))
    {
        return Some(done);
    }
    if token_call
        && let Some(done) =
            refuse(limits.hit(&format!("t:{address}"), TOKENS_PER_ADDRESS, MINUTE, now))
    {
        return Some(done);
    }
    if let Some(token) = bearer {
        let session = if issued_shape(token) {
            short(&hex(&token_hash(token)))
        } else {
            format!("other:{address}")
        };
        if let Some(done) = refuse(limits.hit(&format!("s:{session}"), PER_SESSION, MINUTE, now)) {
            return Some(done);
        }
        if makes_something(&request.method, &request.path)
            && let Some(done) =
                refuse(limits.hit(&format!("m:{session}"), MAKING_PER_SESSION, HOUR, now))
        {
            return Some(done);
        }
        if writes_profile(&request.method, &request.path)
            && let Some(done) = refuse(limits.hit(
                &format!("p:{session}"),
                PROFILE_WRITES_PER_SESSION,
                HOUR,
                now,
            ))
        {
            return Some(done);
        }
    }
    None
}

async fn dispatch<B: Backend + 'static>(
    db: Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: Incoming,
) -> Response {
    // The one other call that needs no sign-in: whether the service is up, and nothing about it.
    if request.method == "GET" && request.path == "/v1/health" {
        return Response {
            status: 200,
            body: json!({ "ok": true }),
        };
    }
    // A cloud machine's token opens its own few calls, and none of the ones below.
    if let Some(done) = crate::machine_calls::machine(&db, sign_ins, now, &request).await {
        return done;
    }
    // Signing in waits on the provider, so it is answered here rather than on a blocking thread.
    if request.path == "/v1/sign-in" {
        return sign_ins
            .handle(&*db, now, &request.method, &request.body)
            .await;
    }
    // The website's session, traded for a short token of the hub's own. The bearer here is Clerk's, not the hub's.
    if request.path == WEBSITE_SIGN_IN {
        let token = request
            .authorization
            .as_deref()
            .and_then(|v| v.strip_prefix("Bearer "));
        return sign_ins
            .website_session(&*db, now, &request.method, token)
            .await;
    }
    // A short token for the shared-project channel. The session lookup is storage, so it is made where storage may
    // block; the signing after it is local and quick.
    if request.path == "/v1/realtime-token" {
        let who = if sign_ins.realtime_on() {
            let token = request
                .authorization
                .as_deref()
                .and_then(|v| v.strip_prefix("Bearer "))
                .map(str::to_owned);
            let db = Arc::clone(&db);
            match tokio::task::spawn_blocking(move || token.map(|t| db.user_of(&t, now))).await {
                Ok(found) => found,
                Err(_) => return api::failure(500, "the request could not be handled"),
            }
        } else {
            None
        };
        return sign_ins.realtime_token(now, &request.method, who);
    }
    // An upload address for the caller's own photo or banner: the sign-in lookup is storage, the asking after it is not.
    if request.path == PICTURE {
        let who = if sign_ins.pictures_on() {
            let token = request
                .authorization
                .as_deref()
                .and_then(|v| v.strip_prefix("Bearer "))
                .map(str::to_owned);
            let db = Arc::clone(&db);
            match tokio::task::spawn_blocking(move || token.map(|t| db.user_of(&t, now))).await {
                Ok(found) => found,
                Err(_) => return api::failure(500, "the request could not be handled"),
            }
        } else {
            None
        };
        return sign_ins
            .picture_ticket(now, &request.method, who, &request.body)
            .await;
    }
    // A project page reads GitHub, and its upload address asks the file storage: both wait on the network.
    if let Some(done) = crate::page_answer::answer(&db, sign_ins, now, &request).await {
        return done;
    }
    if let Some(done) = crate::apps::answer(&db, sign_ins, now, &request).await {
        return done;
    }
    if let Some(done) = crate::search::answer(&db, sign_ins, now, &request).await {
        return done;
    }
    if let Some(done) = crate::cloud::answer(&db, sign_ins, now, &request).await {
        return done;
    }
    if let Some(done) = crate::keys::answer(&db, sign_ins, now, &request).await {
        return done;
    }
    // Publishing reads the repository from GitHub before the check decides.
    if let Some(done) = crate::review_answer::answer(&db, sign_ins, now, &request).await {
        return done;
    }
    // A call that asks to be held until there is something to say.
    if let Some(done) = crate::waiting::answer(&db, now, &request).await {
        return done;
    }
    // Storage is synchronous, so it works on a thread that may block.
    let handled = tokio::task::spawn_blocking(move || {
        api::handle(
            &*db,
            now,
            Request {
                method: &request.method,
                path: &request.path,
                query: &request.query,
                bearer: request
                    .authorization
                    .as_deref()
                    .and_then(|v| v.strip_prefix("Bearer ")),
                idempotency_key: request.idempotency_key.as_deref(),
                body: &request.body,
            },
        )
    });
    handled
        .await
        .unwrap_or_else(|_| api::failure(500, "the request could not be handled"))
}

pub async fn answer<B: Backend + 'static>(
    db: Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: Incoming,
) -> Response {
    let request_id = random_hex(6).unwrap_or_else(|_| "-".to_owned());
    let mut done = 'reply: {
        if request.body.len() > body_limit(&request.method, &request.path) {
            break 'reply api::failure(413, "the request body is too large or was cut off");
        }
        if request.query.len() > MAX_QUERY {
            break 'reply api::failure(414, "the address is too long");
        }
        // Only the desktop app calls this service. A browser's preflight is refused outright, so no origin is ever
        // allowed to read a reply.
        if request.method == "OPTIONS" {
            break 'reply api::failure(405, "this service is not for browsers");
        }
        if !request.body.is_empty() && !json_media(request.content_type.as_deref()) {
            break 'reply api::failure(415, "send the body as application/json");
        }
        if let Some(refused) = limited(sign_ins, now, &request) {
            break 'reply refused;
        }
        let signing_in = (request.path == "/v1/sign-in" || request.path == WEBSITE_SIGN_IN)
            && request.method == "POST";
        let (shown, client) = (
            Incoming {
                method: request.method.clone(),
                path: request.path.clone(),
                client: request.client.clone(),
                ..Incoming::default()
            },
            request.client.clone(),
        );
        let reply = dispatch(db, sign_ins, now, request).await;
        crate::waiting::wrote(&shown.method, &shown.path, reply.status);
        if reply.status == 401 {
            sign_ins.limits().note(
                &format!("f:{}", client.as_deref().unwrap_or("unknown")),
                FAILURE_WINDOW,
                now,
            );
        }
        let event = match reply.status {
            200 if signing_in => Some("sign_in"),
            401 => Some("auth_failed"),
            403 => Some("denied"),
            429 => Some("rate_limited"),
            500.. => Some("server_error"),
            _ => None,
        };
        if let Some(event) = event {
            log(event, &shown, reply.status, &request_id);
        }
        reply
    };
    // A failure carries an id the person can quote and an operator can find in the log.
    if done.status >= 400
        && let Value::Object(body) = &mut done.body
    {
        body.insert("request_id".to_owned(), Value::String(request_id));
    }
    done
}

#[cfg(test)]
#[path = "answer_tests.rs"]
mod tests;

#[cfg(test)]
mod limit_key_tests {
    #[test]
    fn one_ipv6_network_counts_as_one_address_and_made_up_tokens_count_under_it() {
        assert_eq!(
            super::counted_address("2001:db8:1:2:aaaa::1"),
            super::counted_address("2001:db8:1:2:bbbb::9")
        );
        assert_ne!(
            super::counted_address("2001:db8:1:2::1"),
            super::counted_address("2001:db8:1:3::1")
        );
        assert_eq!(super::counted_address("203.0.113.5"), "203.0.113.5");
        assert!(super::issued_shape(&format!("vivs_{}", "a".repeat(64))));
        assert!(!super::issued_shape("vivs_short") && !super::issued_shape("anything"));
    }
}
