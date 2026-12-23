//! Settings, Source control. `project` is a key from the page, empty for all projects. A Linear key goes in and never
//! comes back out.

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::settings::source_control::{self, tools};

use crate::chat::{failed, json};
use crate::job::Job;
use crate::providers::read;
use crate::settings::change;

#[allow(dead_code)]
fn of(project: &str) -> Option<&str> {
    (!project.is_empty()).then_some(project)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn source_control_page(project: String) -> Result<String> {
    json(&source_control::page(of(&project)))
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_source_control_switch(project: String, which: String, on: bool) -> Result<()> {
    source_control::set_switch(of(&project), &which, on).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_source_control_writing(project: String, writing: String) -> Result<()> {
    source_control::set_writing(of(&project), &writing).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_review_thread(project: String, thread: String) -> Result<()> {
    source_control::set_review_thread(of(&project), &thread).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
/// An empty provider is the app's default model.
#[napi(catch_unwind)]
pub fn set_source_control_writer(project: String, provider: String, model: String) -> Result<()> {
    let pick = (!provider.is_empty()).then_some(source_control::Pick { provider, model });
    source_control::set_writer(of(&project), pick).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_reviewer(project: String, provider: String, model: String) -> Result<()> {
    source_control::set_reviewer(of(&project), source_control::Pick { provider, model })
        .map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn reset_source_control(project: String) -> Result<()> {
    source_control::reset(&project).map_err(failed)
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn source_control_models() -> AsyncTask<Job> {
    read(|| async { Ok(source_control::models().await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn source_control_tools() -> AsyncTask<Job> {
    read(|| async { Ok(tools::list().await) })
}

#[allow(dead_code)]
/// Only after the person has seen the command and agreed. The promise gives what to say.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn install_source_control_tool(name: String) -> AsyncTask<Job> {
    Job::task(move || {
        crate::runtime()?
            .block_on(tools::install(&name))
            .map_err(failed)
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn linear_account() -> AsyncTask<Job> {
    read(|| async { Ok(source_control::linear_account().await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn connect_linear(key: String) -> AsyncTask<Job> {
    read(move || source_control::connect_linear(key))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn disconnect_linear() -> AsyncTask<Job> {
    change(|| async {
        source_control::disconnect_linear().await;
        Ok(())
    })
}
