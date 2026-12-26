//! Settings, a page at a time: what it shows as JSON, and its changes.

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::saved::{appearance, shortcuts};
use vivianne_host::settings::{failure_rules, file_access, layout, reliability, updates};

use crate::chat::{failed, json};
use crate::job::Job;

/// A change that writes the disk, off the drawing thread. The promise is refused with why it was not saved.
pub(crate) fn change<F>(work: impl FnOnce() -> F + Send + 'static) -> AsyncTask<Job>
where
    F: std::future::Future<Output = std::result::Result<(), String>>,
{
    Job::task(move || {
        crate::runtime()?.block_on(work()).map_err(failed)?;
        Ok(String::new())
    })
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn update_status() -> Result<String> {
    json(&updates::status())
}

#[allow(dead_code)]
/// Asks the release feed. The answer is in `update_status`.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn check_for_update() -> AsyncTask<Job> {
    change(|| async {
        updates::check().await;
        Ok(())
    })
}

#[allow(dead_code)]
/// Downloads and verifies the offered build; progress is in `update_status`.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn download_update() -> AsyncTask<Job> {
    change(|| async {
        updates::download().await;
        Ok(())
    })
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn open_update_installer() -> Result<()> {
    updates::open_installer().map_err(failed)
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn reliability_page() -> Result<String> {
    json(&reliability::read())
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_failure_rule(id: String, retries: u32, wait: u32, then: String) -> AsyncTask<Job> {
    change(move || async move { failure_rules::set_rule(&id, retries, wait, &then).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn add_failure_rule_model(id: String, text: String) -> AsyncTask<Job> {
    change(move || async move { failure_rules::add_rule_model(&id, &text).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn remove_failure_rule_model(id: String, index: u32) -> AsyncTask<Job> {
    change(move || async move { failure_rules::remove_rule_model(&id, index as usize).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn reset_failure_rules() -> AsyncTask<Job> {
    change(failure_rules::reset_rules)
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_archive_old_threads(on: bool) -> AsyncTask<Job> {
    change(move || reliability::set_archive_old_threads(on))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn restore_archived_thread(id: String) -> AsyncTask<Job> {
    change(move || async move { reliability::restore_archived_thread(&id) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_economy_tools(on: bool) -> AsyncTask<Job> {
    change(move || reliability::set_economy_tools(on))
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_tool_profile(profile: String) -> AsyncTask<Job> {
    change(move || reliability::set_tool_profile(profile))
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_start_mode(mode: String) -> AsyncTask<Job> {
    change(move || reliability::set_start_mode(mode))
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_reflect_on_use(on: bool) -> AsyncTask<Job> {
    change(move || reliability::set_reflect_on_use(on))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_hivemind(on: bool) -> AsyncTask<Job> {
    change(move || reliability::set_hivemind(on))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_hivemind_model(text: String) -> AsyncTask<Job> {
    change(move || async move { reliability::set_hivemind_model(&text).await })
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn export_hivemind() -> Result<String> {
    reliability::export_hivemind().map_err(failed)
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_watch(on: bool) -> AsyncTask<Job> {
    change(move || reliability::set_watch(on))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_profiler(on: bool) -> AsyncTask<Job> {
    change(move || reliability::set_profiler(on))
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_watch_ledger(on: bool) -> AsyncTask<Job> {
    change(move || reliability::set_watch_ledger(on))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_tool_tuning(on: bool) -> AsyncTask<Job> {
    change(move || reliability::set_tool_tuning(on))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_tool_tuning_model(text: String) -> AsyncTask<Job> {
    change(move || async move { reliability::set_tool_tuning_model(&text).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn revert_tuned_tool(tool: String) -> AsyncTask<Job> {
    change(move || async move {
        reliability::revert_tuned_tool(&tool);
        Ok(())
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn add_fallback(text: String) -> AsyncTask<Job> {
    change(move || async move { reliability::add_fallback(&text).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn remove_fallback(index: u32) -> AsyncTask<Job> {
    change(move || reliability::remove_fallback(index as usize))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_limit(key: String, value: f64) -> AsyncTask<Job> {
    change(move || async move { reliability::set_limit(&key, value).await })
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn file_access_page() -> Result<String> {
    json(&file_access::read())
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_default_sandbox(mode: String) -> AsyncTask<Job> {
    change(move || async move { file_access::set_default(&mode).await })
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn appearance_page() -> Result<String> {
    json(&appearance::get())
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_appearance(look: String) -> Result<()> {
    appearance::set(serde_json::from_str(&look).map_err(failed)?);
    Ok(())
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn layout_page() -> Result<String> {
    json(&layout::read())
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_sidebar_side(side: String) -> Result<()> {
    layout::set_sidebar_side(&side).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_shortcut(id: String, keys: String) -> Result<()> {
    shortcuts::set_keys(&id, &keys).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn reset_shortcut(id: String) -> Result<()> {
    shortcuts::reset(&id).map_err(failed)
}
