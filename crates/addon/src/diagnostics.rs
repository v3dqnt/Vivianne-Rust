//! Settings, Diagnostics.

use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::settings::diagnostics;

use crate::chat::failed;
use crate::job::Job;
use crate::providers::read;
use crate::settings::change;

/// The version of this app.
#[napi(catch_unwind)]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn sharing_page() -> AsyncTask<Job> {
    read(|| async { Ok(diagnostics::sharing().await) })
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_sharing(on: bool) -> AsyncTask<Job> {
    change(move || diagnostics::set_sharing(on))
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_report_address(address: String) -> AsyncTask<Job> {
    change(move || async move { diagnostics::set_endpoint(&address).await })
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn recorded_page() -> AsyncTask<Job> {
    read(|| async { Ok(diagnostics::recorded().await) })
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn clear_recorded() -> AsyncTask<Job> {
    change(diagnostics::clear)
}

/// The promise gives what to say about where the report went.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn send_report(text: String, attach: bool) -> AsyncTask<Job> {
    Job::task(move || {
        crate::runtime()?
            .block_on(diagnostics::send(&text, attach))
            .map_err(failed)
    })
}

/// The skills found, as JSON rows; `workspace` is the open folder, whose own skills are included.
#[napi(catch_unwind)]
pub fn skills_page(workspace: Option<String>) -> napi::Result<String> {
    crate::chat::json(&vivianne_host::settings::skills::list(workspace.as_deref()))
}

/// The skills that fit `query`, best first, as JSON rows.
#[napi(catch_unwind)]
pub fn skills_search(workspace: Option<String>, query: String) -> napi::Result<String> {
    crate::chat::json(&vivianne_host::settings::skills::search(
        workspace.as_deref(),
        &query,
    ))
}

#[napi(catch_unwind)]
pub fn set_skill_enabled(name: String, on: bool) -> napi::Result<()> {
    vivianne_host::settings::skills::set_enabled(&name, on).map_err(failed)
}
