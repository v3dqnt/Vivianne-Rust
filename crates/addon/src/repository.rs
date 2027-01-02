//! A folder's repository: the Git, Reviews and Issues pages. One object per folder.

use std::sync::Arc;

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::source::{actions, github, issues, linear, overview, pulls, releases, review};

use crate::chat::{failed, json, word};
use crate::job::Job;
use crate::providers::read;
use crate::settings::change;

fn number(value: i64) -> std::result::Result<u64, String> {
    u64::try_from(value).map_err(|_| "That is not a number on GitHub.".to_owned())
}

#[napi]
#[derive(Debug)]
pub struct NativeRepository {
    repository: Arc<overview::Repository>,
}

impl NativeRepository {
    fn root(&self) -> String {
        self.repository.root().to_owned()
    }
}

#[napi]
impl NativeRepository {
    #[allow(clippy::needless_pass_by_value)]
    #[napi(constructor)]
    #[must_use]
    pub fn new(root: String) -> Self {
        Self {
            repository: Arc::new(overview::Repository::new(&root)),
        }
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn overview(&self, ask_github: bool) -> AsyncTask<Job> {
        let repository = self.repository.clone();
        read(move || async move { Ok(repository.overview(ask_github).await) })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn sync(&self, wanted: String) -> Result<AsyncTask<Job>> {
        let wanted: overview::Move = word(wanted).map_err(failed)?;
        let root = self.root();
        Ok(read(
            move || async move { overview::sync(&root, wanted).await },
        ))
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn check_out(&self, branch: String, pr: Option<i64>) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move {
            let pr = pr.map(number).transpose()?;
            overview::check_out(&root, &branch, pr).await
        })
    }

    /// `draft` is a JSON object: `{branch, base, needsPush, title, body, draft}`.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn open_pull(&self, draft: String) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move {
            let draft: overview::PullDraft = serde_json::from_str(&draft)
                .map_err(|_| "That is not a pull request.".to_owned())?;
            overview::open_pull(&root, &draft).await
        })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn pulls(&self, closed: bool) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { pulls::open_list(&root, closed).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn pull(&self, id: i64) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { pulls::read(&root, number(id)?).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn set_pull_open(&self, id: i64, open: bool) -> AsyncTask<Job> {
        let root = self.root();
        change(move || async move { pulls::set_open(&root, number(id)?, open).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn comment(&self, id: i64, text: String) -> AsyncTask<Job> {
        let root = self.root();
        change(move || async move { github::comment(&root, number(id)?, &text).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn prepare_merge(&self, id: i64) -> AsyncTask<Job> {
        let repository = self.repository.clone();
        read(move || async move { repository.prepare_merge(number(id)?).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn merge(&self, id: i64, headline: String, body: String, auto: bool) -> AsyncTask<Job> {
        let repository = self.repository.clone();
        read(move || async move { repository.merge(number(id)?, &headline, &body, auto).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn issues(&self, closed: bool) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { issues::open_list(&root, closed).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn issue(&self, id: i64) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { issues::read(&root, number(id)?).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn create_issue(&self, title: String) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { issues::create(&root, &title).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn set_issue_open(&self, id: i64, open: bool) -> AsyncTask<Job> {
        let root = self.root();
        change(move || async move { issues::set_open(&root, number(id)?, open).await })
    }

    #[napi(catch_unwind)]
    pub fn watched(&self) -> Result<String> {
        json(&actions::watched(self.repository.root()))
    }

    #[allow(clippy::needless_pass_by_value)]
    #[napi(catch_unwind)]
    pub fn watch(&self, typed: String) -> Result<String> {
        actions::watch(self.repository.root(), &typed).map_err(failed)
    }

    #[allow(clippy::needless_pass_by_value)]
    #[napi(catch_unwind)]
    pub fn unwatch(&self, repo: String) -> Result<()> {
        actions::unwatch(self.repository.root(), &repo).map_err(failed)
    }

    /// `target` is a watched `owner/repo`; none is the folder's own.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn runs(&self, target: Option<String>) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { actions::runs(&root, target.as_deref()).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn run(&self, target: Option<String>, id: i64) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { actions::read(&root, target.as_deref(), number(id)?).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn job_log(&self, target: Option<String>, job: i64) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { actions::job_log(&root, target.as_deref(), number(job)?).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn change_run(
        &self,
        target: Option<String>,
        id: i64,
        wanted: String,
    ) -> Result<AsyncTask<Job>> {
        let wanted: actions::Move = word(wanted).map_err(failed)?;
        let root = self.root();
        Ok(change(move || async move {
            actions::change(&root, target.as_deref(), number(id)?, wanted).await
        }))
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn releases(&self) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { releases::open_list(&root).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn review_pane(&self, id: i64, head: String) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { review::pane(&root, number(id)?, &head).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn start_review(&self, id: i64) -> AsyncTask<Job> {
        let root = self.root();
        change(move || async move { review::start(&root, number(id)?).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn stop_review(&self, id: i64) -> AsyncTask<Job> {
        let root = self.root();
        change(move || async move { review::stop(&root, number(id)?).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn send_findings(&self, id: i64, chosen: Vec<u32>) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move {
            let chosen: Vec<usize> = chosen.into_iter().map(|at| at as usize).collect();
            review::send(&root, number(id)?, &chosen).await
        })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn explain(&self, id: i64) -> AsyncTask<Job> {
        let root = self.root();
        read(move || async move { review::explain(&root, number(id)?).await })
    }
}

#[allow(dead_code)]
#[napi(ts_return_type = "Promise<string>")]
pub fn linear_connected() -> AsyncTask<Job> {
    read(|| async { Ok(linear::connected().await) })
}

#[allow(dead_code)]
#[napi(ts_return_type = "Promise<string>")]
pub fn linear_assigned() -> AsyncTask<Job> {
    read(|| async { linear::assigned().await })
}
