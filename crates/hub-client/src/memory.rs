//! Keeps a person's memories the same on their devices, through the service. What a device did is sent as lists of
//! things done, in order; once all of them are in, it takes the account's copy. Nothing is dropped when the service
//! says no: it stays written down here and is tried again.

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Client, Error, Request, Transport, segment};

#[derive(Deserialize)]
struct Rev {
    rev: u64,
}

#[derive(Deserialize)]
struct Did {
    replies: Vec<Value>,
}

#[derive(Deserialize)]
struct Whole {
    rev: u64,
    body: String,
}

/// A memory on this device.
#[async_trait]
pub trait Kept: Sync {
    type List: Serialize + Send + Sync;
    /// What the service calls it: `life` or `code`.
    fn part(&self) -> &'static str;
    /// From now on what is done to it is written down to be sent, beginning with all it holds.
    async fn join(&self) -> Result<(), String>;
    /// The list to send next.
    async fn next(&self) -> Result<Option<Self::List>, String>;
    /// The service did it, and said this of each thing.
    async fn sent(&self, list: Self::List, replies: Vec<Value>) -> Result<(), String>;
    /// The account's revision it holds.
    async fn held(&self) -> Result<u64, String>;
    /// Takes the account's copy; `false` when it may not yet.
    async fn take(&self, packed: Vec<u8>, rev: u64) -> Result<bool, String>;
}

impl<T: Transport> Client<T> {
    /// Sends what was done here, then takes what the account holds if that is something else. Whether it took it.
    ///
    /// # Errors
    /// `NotFound` when the service has no memory yet. Otherwise why it stopped: what is left is sent next time.
    pub async fn sync_memory<K: Kept>(&self, kept: &K) -> Result<bool, Error> {
        let path = format!("/v1/memory/{}", segment(kept.part()));
        let rev = || self.call::<Rev>(Request::get(format!("{path}/rev")), true);
        // Asked first: nothing is written down for a service that would never take it.
        rev().await?;
        let here = |why: String| Error::Refused(format!("the memory on this device: {why}"));
        kept.join().await.map_err(here)?;
        while let Some(list) = kept.next().await.map_err(here)? {
            let sent = serde_json::to_value(&list).map_err(|_| Error::BadReply)?;
            let did: Did = self.call(Request::post(path.clone(), sent), true).await?;
            kept.sent(list, did.replies).await.map_err(here)?;
        }
        let now = rev().await?.rev;
        if now == 0 || now == kept.held().await.map_err(here)? {
            return Ok(false);
        }
        // ponytail: the whole copy each time it changed; send only what is new if they grow past a megabyte or so.
        let whole: Whole = self
            .call(Request::get(format!("{path}/file")), true)
            .await?;
        let packed = STANDARD.decode(whole.body).map_err(|_| Error::BadReply)?;
        kept.take(packed, whole.rev).await.map_err(here)
    }

    /// Empties a memory in the account, for every device.
    ///
    /// # Errors
    /// The service refused or did not answer.
    pub async fn erase_memory(&self, part: &str) -> Result<(), Error> {
        let path = format!("/v1/memory/{}", segment(part));
        self.call::<Value>(Request::delete(path), true)
            .await
            .map(drop)
    }
}
