//! The Git client of one folder: its commits with their graph, one commit, and its diffs. One object per folder.

use std::path::Path;
use std::sync::Arc;

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::git::{History, PatchAsk, Scope};

use crate::chat::{failed, json};
use crate::job::Job;
use crate::providers::read;

#[napi]
#[derive(Debug)]
pub struct NativeGit {
    history: Arc<History>,
}

#[napi]
impl NativeGit {
    #[napi(constructor)]
    #[must_use]
    pub fn new(root: String) -> Self {
        Self {
            history: Arc::new(History::new(Path::new(&root))),
        }
    }

    /// `scope` is a JSON object: `{of: 'all' | 'current'}` or `{of: 'ref', name}`.
    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn open(&self, scope: String) -> AsyncTask<Job> {
        let history = self.history.clone();
        read(move || async move {
            let scope: Scope =
                serde_json::from_str(&scope).map_err(|_| "That is not a branch.".to_owned())?;
            Ok(history.open(scope).await?)
        })
    }

    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn more(&self) -> AsyncTask<Job> {
        let history = self.history.clone();
        read(move || async move { Ok(history.more().await?) })
    }

    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn refresh(&self) -> AsyncTask<Job> {
        let history = self.history.clone();
        read(move || async move { Ok(history.refresh().await?) })
    }

    /// Shows only the commits the words find; all of them again for none.
    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn search(&self, typed: String) -> AsyncTask<Job> {
        let history = self.history.clone();
        read(move || async move { Ok(history.search(&typed).await) })
    }

    #[napi(catch_unwind)]
    pub fn extent(&self) -> Result<String> {
        json(&self.history.extent())
    }

    /// The rows in sight. Nothing is asked of git.
    #[napi(catch_unwind)]
    pub fn rows(&self, from: u32, count: u32) -> Result<String> {
        json(&self.history.rows(from as usize, count as usize))
    }

    #[napi(catch_unwind)]
    pub fn place(&self, oid: String) -> Result<String> {
        json(&self.history.place(&oid))
    }

    #[napi(catch_unwind)]
    pub fn listed(&self) -> Result<String> {
        json(&self.history.listed())
    }

    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn details(&self, oid: String, against: u32) -> AsyncTask<Job> {
        let history = self.history.clone();
        read(move || async move { Ok(history.details(&oid, against as usize).await?) })
    }

    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn containing(&self, oid: String) -> AsyncTask<Job> {
        let history = self.history.clone();
        read(move || async move { Ok(history.containing(&oid).await?) })
    }

    /// `ask` is a JSON object: `{oid, path, from?, parent?, whole?, ignoreSpace?}`.
    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn patch(&self, ask: String) -> Result<AsyncTask<Job>> {
        let ask: PatchAsk =
            serde_json::from_str(&ask).map_err(|_| failed("That is not a file."))?;
        let history = self.history.clone();
        Ok(read(move || async move { Ok(history.patch(&ask).await?) }))
    }
}
