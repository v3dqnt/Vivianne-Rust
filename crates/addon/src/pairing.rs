//! The Pair page of one folder.

use std::path::PathBuf;
use std::sync::Arc;

use napi::bindgen_prelude::AsyncTask;
use napi::{Env, JsFunction, Result};
use napi_derive::napi;
use tokio::sync::mpsc::unbounded_channel;
use vivianne_host::pairing::PairPage;

use crate::chat::listener;
use crate::job::Job;
use crate::providers::read;

#[napi]
#[derive(Debug)]
pub struct NativePairing {
    page: Arc<PairPage>,
}

#[napi]
impl NativePairing {
    #[napi(constructor)]
    #[must_use]
    pub fn new(folder: String) -> Self {
        Self {
            page: Arc::new(PairPage::new(PathBuf::from(folder))),
        }
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn read(&self) -> AsyncTask<Job> {
        let page = self.page.clone();
        read(move || async move { Ok(page.read().await) })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn pair(&self, name: String, code: String, remote: String) -> AsyncTask<Job> {
        let page = self.page.clone();
        read(move || async move {
            page.pair(&name, &code, &remote).await;
            Ok(page.read().await)
        })
    }

    /// Makes an invitation link; the page then shows it until it is used, revoked or left.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn invite(&self, name: String) -> AsyncTask<Job> {
        let page = self.page.clone();
        read(move || async move {
            page.invite(&name).await;
            Ok(page.read().await)
        })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn revoke(&self, id: String) -> AsyncTask<Job> {
        let page = self.page.clone();
        read(move || async move {
            page.revoke(&id);
            Ok(page.read().await)
        })
    }

    #[allow(clippy::needless_pass_by_value, clippy::unused_self)]
    /// What a pasted invitation link offers, as JSON, or why it is not one. Never the secret.
    #[napi(catch_unwind)]
    pub fn preview(&self, link: String) -> String {
        match PairPage::preview(&link) {
            Ok(offer) => serde_json::json!({ "ok": offer }).to_string(),
            Err(why) => serde_json::json!({ "problem": why }).to_string(),
        }
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn join(&self, name: String, link: String) -> AsyncTask<Job> {
        let page = self.page.clone();
        read(move || async move {
            page.join(&name, &link).await;
            Ok(page.read().await)
        })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn connect(&self) -> AsyncTask<Job> {
        let page = self.page.clone();
        read(move || async move {
            page.connect("").await;
            Ok(page.read().await)
        })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn disconnect(&self) -> AsyncTask<Job> {
        let page = self.page.clone();
        read(move || async move {
            page.disconnect().await;
            Ok(page.read().await)
        })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn send(&self, text: String) -> AsyncTask<Job> {
        let page = self.page.clone();
        read(move || async move {
            page.send(&text).await;
            Ok(page.read().await)
        })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn allow_merge(&self) -> AsyncTask<Job> {
        let page = self.page.clone();
        read(move || async move {
            page.allow_merge().await;
            Ok(page.read().await)
        })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn dismiss_notes(&self) -> AsyncTask<Job> {
        let page = self.page.clone();
        read(move || async move {
            page.dismiss_notes();
            Ok(page.read().await)
        })
    }
}

#[allow(dead_code)]
/// Calls back each time a Pair page should be read again.
#[napi(catch_unwind, ts_args_type = "onChanges: (json: string) => void")]
pub fn watch_pairing(env: Env, on_changes: JsFunction) -> Result<()> {
    let runtime = crate::runtime()?;
    let (tx, rx) = unbounded_channel();
    runtime.spawn(PairPage::watch(tx));
    listener(env, &runtime, on_changes, rx, |()| {})
}
