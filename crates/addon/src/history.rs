//! The Changes page, one object per folder.

use std::path::PathBuf;
use std::sync::Arc;

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::panels::history::{Ask, History, Move};

use crate::chat::{failed, json, word};
use crate::job::Job;
use crate::providers::read;
use crate::settings::change;

#[napi]
pub struct NativeHistory {
    history: Arc<History>,
}

impl std::fmt::Debug for NativeHistory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.history.fmt(f)
    }
}

#[napi]
impl NativeHistory {
    #[napi(constructor)]
    #[must_use]
    pub fn new(root: String) -> Self {
        Self {
            history: Arc::new(History::new(&PathBuf::from(root))),
        }
    }

    /// The promise gives whether anything changed.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn refresh(&self) -> AsyncTask<Job> {
        let history = self.history.clone();
        read(move || async move { Ok(history.refresh().await) })
    }

    #[napi(catch_unwind)]
    pub fn view(&self) -> Result<String> {
        json(&self.history.view())
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn commit_files(&self, hash: String) -> AsyncTask<Job> {
        let history = self.history.clone();
        read(move || async move { history.commit_files(&hash).await })
    }

    /// `ask` is a JSON object saying which list the file was picked from.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn diff(&self, ask: String) -> AsyncTask<Job> {
        let history = self.history.clone();
        read(move || async move {
            let ask: Ask = serde_json::from_str(&ask)
                .map_err(|_| "That is not a file of this page.".to_owned())?;
            history.diff(ask).await
        })
    }

    #[allow(clippy::needless_pass_by_value)]
    #[napi(catch_unwind)]
    pub fn discard_question(&self, paths: Vec<String>) -> Result<String> {
        json(&self.history.discard_question(&paths))
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn work_move(&self, kind: String, paths: Vec<String>) -> Result<AsyncTask<Job>> {
        let kind: Move = word(kind).map_err(failed)?;
        let history = self.history.clone();
        Ok(change(move || async move {
            history.work_move(kind, &paths).await
        }))
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn commit(&self, message: String) -> AsyncTask<Job> {
        let history = self.history.clone();
        change(move || async move { history.commit(&message).await })
    }
}

#[allow(dead_code)]
/// A title and a body written from the changes, or with `pr` from the branch's commits into `base`.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn suggest_message(root: String, pr: bool, base: String, branch: String) -> AsyncTask<Job> {
    read(move || async move {
        let (title, body) = vivianne_host::suggest::message(&root, pr, &base, &branch).await?;
        Ok(serde_json::json!({ "title": title, "body": body }))
    })
}
