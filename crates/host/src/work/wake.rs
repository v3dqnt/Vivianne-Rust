//! The wake signal: the database says on the person's own channel (`person:<user id>`) that a job of theirs changed, and
//! this computer makes its usual call at once. The signal carries nothing, and polling goes on as before without it.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use tokio::sync::{Notify, mpsc};
use tokio::task::JoinHandle;
use vivianne_hub_client::realtime::RealtimeTokens;
use vivianne_hub_client::{Client, Error, Transport};
use vivianne_realtime::link::{self, Config, Heard, Tokens};
use vivianne_realtime::session::{Event, Status};

/// What a computer is signalled about. What it says of its own jobs goes out as `job`, for phones.
const WORK: &str = "work";
/// How long until a service without a channel, or one that could not be asked, is asked again.
const ASK_AGAIN: Duration = Duration::from_mins(30);

/// Cuts a wait short. A signal that comes while a call is under way is kept for the next wait, and many become one.
#[derive(Debug, Default)]
pub(super) struct Wake {
    /// The wait for the next job.
    pub idle: Notify,
    /// The wait of the job being done, for its answers and Stop.
    pub busy: Notify,
}

impl Wake {
    fn now(&self) {
        self.idle.notify_one();
        self.busy.notify_one();
    }

    fn heard(&self, heard: &Heard) {
        match heard {
            // Whatever was said while not joined was missed, so every join looks once.
            Heard::Status(Status::Joined) => self.now(),
            Heard::Event(Event::Broadcast { event, .. }) if event == WORK => self.now(),
            _ => {}
        }
    }
}

/// Listens for as long as it is kept.
#[derive(Debug)]
pub(super) struct Listening(JoinHandle<()>);

impl Drop for Listening {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Keeps a token and hands it to the channel.
struct Forward<T>(RealtimeTokens<T>);

#[async_trait]
impl<T: Transport + Send + Sync + 'static> Tokens for Forward<T> {
    async fn token(&self) -> Result<(String, u64), String> {
        self.0.token().await
    }
}

/// The token's `sub`, which names the channel. The server checks it again: this only chooses what to ask for.
fn whose(token: &str) -> Option<String> {
    let claims = URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?).ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&claims).ok()?;
    claims["sub"]
        .as_str()
        .filter(|sub| !sub.is_empty())
        .map(str::to_owned)
}

pub(super) fn listen<T: Transport + Clone + Send + Sync + 'static>(
    client: Client<T>,
    wake: Arc<Wake>,
) -> Listening {
    Listening(tokio::spawn(async move {
        let config = loop {
            match client.realtime_token().await {
                Ok(token) => {
                    if let (Some(url), Some(key), Some(sub)) =
                        (token.url, token.key, whose(&token.token))
                    {
                        break Config {
                            url: link::socket_url(&url, &key),
                            channel: format!("person:{sub}"),
                            // No key: this channel has nobody to show as here.
                            presence_key: String::new(),
                        };
                    }
                }
                Err(Error::SignedOut) => return,
                Err(_) => {}
            }
            tokio::time::sleep(ASK_AGAIN).await;
        };
        let tokens = Forward(RealtimeTokens::new(client));
        // Held, since the link stops when its commands close. Dropping this task drops the link with it.
        let (_commands, inbox) = mpsc::channel(1);
        let (heard, mut hearing) = mpsc::channel(32);
        tokio::join!(link::run(config, &tokens, inbox, heard), async move {
            while let Some(heard) = hearing.recv().await {
                wake.heard(&heard);
            }
        });
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a wait ends without any time passing.
    async fn woken(wait: &Notify) -> bool {
        tokio::time::timeout(Duration::from_millis(1), wait.notified())
            .await
            .is_ok()
    }

    fn said(event: &str) -> Heard {
        Heard::Event(Event::Broadcast {
            event: event.to_owned(),
            payload: serde_json::Value::Null,
        })
    }

    #[tokio::test]
    async fn signals_before_a_wait_wake_it_once_and_a_phones_signal_not_at_all() {
        let wake = Wake::default();
        wake.heard(&said("job"));
        assert!(!woken(&wake.idle).await);
        wake.heard(&said("work"));
        wake.heard(&said("work"));
        assert!(woken(&wake.idle).await && woken(&wake.busy).await);
        assert!(!woken(&wake.idle).await);
        wake.heard(&Heard::Status(Status::Joined));
        assert!(woken(&wake.idle).await);
    }

    #[test]
    fn the_channel_is_named_by_the_tokens_sub() {
        let claims = URL_SAFE_NO_PAD.encode(r#"{"sub":"user_2x"}"#);
        assert_eq!(whose(&format!("h.{claims}.s")).as_deref(), Some("user_2x"));
        assert_eq!(whose("nonsense"), None);
    }
}
