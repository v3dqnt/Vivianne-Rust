//! What the Changes, Reviews and Issues pages do beyond the repository's own reads: review before a commit, send to a
//! thread, a pending review, labels and branches, and what the pages keep. One object per folder.

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::saved::diff_prefs;
use vivianne_host::source::{branch, handover, issues_write, kept, submit, working};

use crate::chat::{failed, word};
use crate::job::Job;
use crate::providers::read;
use crate::settings::change;

fn number(value: i64) -> std::result::Result<u64, String> {
    u64::try_from(value).map_err(|_| "That is not a number on GitHub.".to_owned())
}

#[napi]
#[derive(Debug)]
pub struct NativeDeveloper {
    root: String,
}

#[napi]
impl NativeDeveloper {
    #[napi(constructor)]
    #[must_use]
    pub fn new(root: String) -> Self {
        Self { root }
    }

    /// The review of the uncommitted changes, and the files' fingerprints it is held against.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn working_pane(&self) -> AsyncTask<Job> {
        let root = self.root.clone();
        read(move || async move { working::pane(&root).await })
    }

    /// `files` is a JSON list of paths (none for all); `thread` the thread it is charged to, or an empty string.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn working_review(&self, files: String, thread: String) -> Result<AsyncTask<Job>> {
        let files: Vec<String> = word(files).map_err(failed)?;
        let root = self.root.clone();
        Ok(change(move || async move {
            working::start(&root, files, (!thread.is_empty()).then_some(thread)).await
        }))
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn working_stop(&self) -> AsyncTask<Job> {
        let root = self.root.clone();
        change(move || async move {
            working::stop(&root);
            Ok(())
        })
    }

    /// Fingerprints of the changed files, and what should not be committed.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn inspect(&self) -> AsyncTask<Job> {
        let root = self.root.clone();
        read(move || async move { working::inspect(&root).await })
    }

    /// `ask` is a JSON object (`handover::Ask`); answers the message to put in a thread.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn handover(&self, ask: String) -> Result<AsyncTask<Job>> {
        let ask: handover::Ask = word(ask).map_err(failed)?;
        let root = self.root.clone();
        Ok(read(
            move || async move { handover::build(&root, ask).await },
        ))
    }

    /// `review` is a JSON object (`submit::Submission`).
    #[napi(ts_return_type = "Promise<string>")]
    pub fn submit_review(&self, id: i64, review: String) -> Result<AsyncTask<Job>> {
        let review: submit::Submission = word(review).map_err(failed)?;
        let root = self.root.clone();
        Ok(read(move || async move {
            submit::submit(&root, number(id)?, &review).await
        }))
    }

    /// `issue` is a JSON object (`issues_write::New`).
    #[napi(ts_return_type = "Promise<string>")]
    pub fn create_issue_with(&self, issue: String) -> Result<AsyncTask<Job>> {
        let issue: issues_write::New = word(issue).map_err(failed)?;
        let root = self.root.clone();
        Ok(read(move || async move {
            issues_write::create(&root, &issue).await
        }))
    }

    /// `edit` is a JSON object (`issues_write::Edit`).
    #[napi(ts_return_type = "Promise<string>")]
    pub fn edit_issue(&self, id: i64, edit: String) -> Result<AsyncTask<Job>> {
        let edit: issues_write::Edit = word(edit).map_err(failed)?;
        let root = self.root.clone();
        Ok(change(move || async move {
            issues_write::edit(&root, number(id)?, &edit).await
        }))
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn labels(&self) -> AsyncTask<Job> {
        let root = self.root.clone();
        read(move || async move { issues_write::labels(&root).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn assignable(&self) -> AsyncTask<Job> {
        let root = self.root.clone();
        read(move || async move { issues_write::assignable(&root).await })
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn make_label(&self, name: String) -> AsyncTask<Job> {
        let root = self.root.clone();
        change(move || async move { issues_write::make_label(&root, &name).await })
    }

    /// The branch name made from an issue's number and title.
    #[napi(catch_unwind)]
    #[must_use]
    pub fn branch_name(&self, id: i64, title: String) -> String {
        branch::name_for(id, &title)
    }

    #[napi(ts_return_type = "Promise<string>")]
    pub fn start_branch(&self, name: String) -> AsyncTask<Job> {
        let root = self.root.clone();
        read(move || async move { branch::start(&root, &name).await })
    }
}

/// What a page kept under `scope`, as JSON (`null` when nothing).
#[napi(catch_unwind)]
pub fn kept_get(scope: String) -> Result<String> {
    kept::get(&scope).map(|v| v.to_string()).map_err(failed)
}

/// Keeps `value` (JSON) under `scope`; `null` forgets it. Done off the drawing thread: the page does not wait for it.
#[napi(ts_return_type = "Promise<string>")]
pub fn kept_put(scope: String, value: String) -> AsyncTask<Job> {
    change(move || async move {
        let value = serde_json::from_str(&value)
            .map_err(|_| "That is not something this can keep.".to_owned())?;
        kept::put(&scope, value)
    })
}

/// Whether the page shows diffs side by side, as chosen in Settings.
#[napi(catch_unwind)]
#[must_use]
pub fn diff_side_by_side() -> bool {
    diff_prefs::get().side_by_side
}

/// Remembers whether diffs are shown side by side.
#[napi(catch_unwind)]
pub fn set_diff_side_by_side(on: bool) {
    let mut prefs = diff_prefs::get();
    prefs.side_by_side = on;
    diff_prefs::set(prefs);
}
