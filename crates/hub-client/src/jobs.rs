//! Jobs from the phone (`vivianne_projects::jobs`), as the computer that does them calls the service.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::json;
use vivianne_projects::jobs::{Device, Finish, NewEvent, Next, NextReply, Part};

use crate::{Client, Error, Request, Transport, segment};

/// Seconds asked to be held: under the client's own time limit.
const HELD_FOR: u64 = 10;

/// A worker as the service lists it.
#[derive(Debug, Clone, Deserialize)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub cloud: bool,
    pub live: bool,
    /// When it was last heard from, in milliseconds. 0 from a service that does not say.
    #[serde(default)]
    pub seen_at: u64,
    /// Its public key, for a cloud worker.
    #[serde(default)]
    pub key: String,
}

#[derive(Deserialize)]
struct All {
    workers: Vec<Listed>,
}

#[derive(Deserialize)]
struct Devices {
    devices: Vec<Device>,
}

/// A provider key the account keeps. `key` is missing when it is the one asked with, or was removed.
#[derive(Deserialize)]
pub struct Key {
    pub rev: u64,
    #[serde(default)]
    pub key: Option<String>,
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Key")
            .field("rev", &self.rev)
            .finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
struct Bytes {
    body: String,
}

impl Bytes {
    fn read(self) -> Result<Vec<u8>, Error> {
        STANDARD.decode(self.body).map_err(|_| Error::BadReply)
    }
}

/// Every call fails with [`Error`] when the service refuses or does not answer.
#[allow(clippy::missing_errors_doc)]
impl<T: Transport> Client<T> {
    pub async fn workers(&self) -> Result<Vec<Listed>, Error> {
        let all: All = self
            .call(Request::get("/v1/workers".to_owned()), true)
            .await?;
        Ok(all.workers)
    }

    /// A rented machine, saying it has nothing more to do: the service ends it.
    pub async fn cloud_sleep(&self) -> Result<(), Error> {
        let done: Result<IgnoredAny, _> = self
            .call(Request::post("/v1/cloud/sleep".to_owned(), json!({})), true)
            .await;
        done.map(drop)
    }

    pub async fn devices(&self) -> Result<Vec<Device>, Error> {
        let all: Devices = self
            .call(Request::get("/v1/devices".to_owned()), true)
            .await?;
        Ok(all.devices)
    }

    /// Nothing that phone signs counts any more.
    pub async fn forget_device(&self, id: &str) -> Result<(), Error> {
        let path = format!("/v1/devices/{}", segment(id));
        self.done(Request::delete(path)).await
    }

    /// The account's key for `provider`, if it is another than revision `have`.
    pub async fn provider_key(&self, provider: &str, have: u64) -> Result<Key, Error> {
        let path = format!("/v1/keys/{}?have={have}", segment(provider));
        self.call(Request::get(path), true).await
    }

    /// Keeps `key` as the account's for `provider`, for all the person's devices. Gives its revision.
    pub async fn put_provider_key(&self, provider: &str, key: &str) -> Result<u64, Error> {
        let path = format!("/v1/keys/{}", segment(provider));
        let kept: Key = self
            .call(Request::put(path, json!({ "key": key })), true)
            .await?;
        Ok(kept.rev)
    }

    /// A worker's regular call: it is here, it keeps its job, or it is given one.
    pub async fn work_next(&self, worker: &str, next: &Next) -> Result<NextReply, Error> {
        let path = format!("/v1/workers/{}/next", segment(worker));
        self.call(Request::post(path, json!(next)), true).await
    }

    /// [`Self::work_next`], held by a service that can until there is something to say (`NextReply::waited`). One
    /// that cannot answers at once.
    pub async fn work_next_waiting(&self, worker: &str, next: &Next) -> Result<NextReply, Error> {
        let path = format!("/v1/workers/{}/next", segment(worker));
        let mut request = Request::post(path, json!(next));
        request.query = format!("wait={HELD_FOR}");
        self.call(request, true).await
    }

    pub async fn forget_worker(&self, worker: &str) -> Result<(), Error> {
        let path = format!("/v1/workers/{}", segment(worker));
        self.done(Request::delete(path)).await
    }

    /// Leaves sealed keys for the worker that has the public key `key`.
    pub async fn put_parcel(&self, worker: &str, key: &str, sealed: &[u8]) -> Result<(), Error> {
        let path = format!("/v1/workers/{}/parcel", segment(worker));
        let body = json!({ "key": key, "body": STANDARD.encode(sealed) });
        self.done(Request::put(path, body)).await
    }

    pub async fn parcel(&self, worker: &str) -> Result<Vec<u8>, Error> {
        let path = format!("/v1/workers/{}/parcel", segment(worker));
        let bytes: Bytes = self.call(Request::get(path), true).await?;
        bytes.read()
    }

    pub async fn job_event(&self, job: &str, event: &NewEvent) -> Result<(), Error> {
        let path = format!("/v1/jobs/{}/events", segment(job));
        self.done(Request::post(path, json!(event))).await
    }

    pub async fn job_finish(&self, job: &str, end: &Finish) -> Result<(), Error> {
        let path = format!("/v1/jobs/{}/finish", segment(job));
        self.done(Request::post(path, json!(end))).await
    }

    /// One part of a file the person sent.
    pub async fn job_part(&self, job: &str, file: usize, part: u64) -> Result<Vec<u8>, Error> {
        let path = format!("/v1/jobs/{}/parts/in/{file}/{part}", segment(job));
        let bytes: Bytes = self.call(Request::get(path), true).await?;
        bytes.read()
    }

    /// One part of a finished file.
    pub async fn put_job_part(
        &self,
        job: &str,
        lease: &str,
        file: usize,
        part: usize,
        bytes: &[u8],
    ) -> Result<(), Error> {
        let path = format!("/v1/jobs/{}/parts/out/{file}/{part}", segment(job));
        let body = Part {
            body: STANDARD.encode(bytes),
            lease: Some(lease.to_owned()),
        };
        self.done(Request::put(path, json!(body))).await
    }

    async fn done(&self, request: Request) -> Result<(), Error> {
        self.call::<IgnoredAny>(request, true).await.map(drop)
    }
}
