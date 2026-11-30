//! One whole request, already read, to its reply: what every host of the service does. `server` is one host; a
//! serverless function is another.

use std::sync::Arc;

use crate::api::{self, Request, Response};
use crate::backend::Backend;
use crate::signin::SignIns;

/// The most a request body may be. A host reads no more than this.
pub const MAX_BODY: usize = 64 * 1024;

/// A request as it came in.
#[derive(Debug, Default)]
pub struct Incoming {
    pub method: String,
    pub path: String,
    pub query: String,
    /// The whole `Authorization` header.
    pub authorization: Option<String>,
    pub idempotency_key: Option<String>,
    pub body: Vec<u8>,
}

pub async fn answer<B: Backend + 'static>(
    db: Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: Incoming,
) -> Response {
    if request.body.len() > MAX_BODY {
        return api::failure(413, "the request body is too large or was cut off");
    }
    // Signing in waits on the provider, so it is answered here rather than on a blocking thread.
    if request.path == "/v1/sign-in" {
        return sign_ins
            .handle(&*db, now, &request.method, &request.body)
            .await;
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
