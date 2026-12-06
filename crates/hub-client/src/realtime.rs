//! The short token for the shared-project channel, asked of the service and kept until shortly before it ends.

use std::sync::Arc;

use tokio::sync::Mutex;
use vivianne_projects::wire::RealtimeToken;

use crate::{Client, Transport};

/// Asked again when less than this is left, so a token never ends in the middle of a call.
const MARGIN_MS: u64 = 60_000;

type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// Supplies the token, signing in through the service's own session. Its `token` has the shape the channel's
/// `Tokens` trait takes (`vivianne-realtime`, which this crate may not depend on), so the host forwards to it.
pub struct RealtimeTokens<T> {
    client: Client<T>,
    held: Mutex<Option<RealtimeToken>>,
    now_ms: Clock,
}

impl<T: Transport> RealtimeTokens<T> {
    #[must_use]
    pub fn new(client: Client<T>) -> Self {
        Self::with_clock(client, Arc::new(wall_clock))
    }

    #[must_use]
    pub fn with_clock(client: Client<T>, now_ms: Clock) -> Self {
        Self {
            client,
            held: Mutex::new(None),
            now_ms,
        }
    }

    /// A token and when it ends, in milliseconds since 1970.
    ///
    /// # Errors
    /// Not signed in, or the service could not be reached or refused.
    pub async fn token(&self) -> Result<(String, u64), String> {
        let now = (self.now_ms)();
        let mut held = self.held.lock().await;
        if let Some(have) = held.as_ref()
            && have.expires_at * 1000 > now + MARGIN_MS
        {
            return Ok((have.token.clone(), have.expires_at * 1000));
        }
        let fresh = self
            .client
            .realtime_token()
            .await
            .map_err(|e| e.to_string())?;
        let answer = (fresh.token.clone(), fresh.expires_at * 1000);
        *held = Some(fresh);
        Ok(answer)
    }
}

impl<T> std::fmt::Debug for RealtimeTokens<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the token it holds.
        f.debug_struct("RealtimeTokens").finish_non_exhaustive()
    }
}

fn wall_clock() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}
