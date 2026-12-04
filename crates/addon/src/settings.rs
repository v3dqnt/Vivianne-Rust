//! Settings, a page at a time: what it shows as JSON, and its changes.

use napi::bindgen_prelude::AsyncTask;
use napi::Result;
use napi_derive::napi;
use vivianne_host::saved::{appearance, shortcuts};
use vivianne_host::settings::{file_access, layout, reliability};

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

#[napi(catch_unwind)]
pub fn reliability_page() -> Result<String> {
    json(&reliability::read())
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_auto_retry(on: bool) -> AsyncTask<Job> {
    change(move || reliability::set_auto_retry(on))
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn add_fallback(text: String) -> AsyncTask<Job> {
    change(move || async move { reliability::add_fallback(&text).await })
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn remove_fallback(index: u32) -> AsyncTask<Job> {
    change(move || reliability::remove_fallback(index as usize))
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_limit(key: String, value: f64) -> AsyncTask<Job> {
    change(move || async move { reliability::set_limit(&key, value).await })
}

#[napi(catch_unwind)]
pub fn file_access_page() -> Result<String> {
    json(&file_access::read())
}

#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_default_sandbox(mode: String) -> AsyncTask<Job> {
    change(move || async move { file_access::set_default(&mode).await })
}

#[napi(catch_unwind)]
pub fn appearance_page() -> Result<String> {
    json(&appearance::get())
}

#[napi(catch_unwind)]
pub fn set_appearance(look: String) -> Result<()> {
    appearance::set(serde_json::from_str(&look).map_err(failed)?);
    Ok(())
}

#[napi(catch_unwind)]
pub fn layout_page() -> Result<String> {
    json(&layout::read())
}

#[napi(catch_unwind)]
pub fn set_sidebar_side(side: String) -> Result<()> {
    layout::set_sidebar_side(&side).map_err(failed)
}

#[napi(catch_unwind)]
pub fn set_shortcut(id: String, keys: String) -> Result<()> {
    shortcuts::set_keys(&id, &keys).map_err(failed)
}

#[napi(catch_unwind)]
pub fn reset_shortcut(id: String) -> Result<()> {
    shortcuts::reset(&id).map_err(failed)
}
