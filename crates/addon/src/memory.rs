//! The Memory page. A project's memory is named by its folder.

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::settings::memory::{self, MemoryPage, engine, hindsight};

use crate::chat::{failed, json};
use crate::job::Job;
use crate::providers::read;
use crate::settings::change;

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn memory_facts(root: String) -> AsyncTask<Job> {
    read(move || async move { Ok(memory::facts(&root).await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_memory_switch(root: String, which: String, on: bool) -> AsyncTask<Job> {
    change(move || async move { memory::set_switch(&root, &which, on).await })
}

#[allow(dead_code)]
/// The promise gives the pages as the store kept them.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn save_memory_pages(root: String, pages: String) -> AsyncTask<Job> {
    read(move || async move {
        let pages: Vec<MemoryPage> =
            serde_json::from_str(&pages).map_err(|_| "Those are not memory pages.".to_owned())?;
        memory::save_pages(&root, pages).await
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn search_memory(root: String, query: String) -> AsyncTask<Job> {
    read(move || async move { Ok(memory::search(&root, &query).await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn tidy_memory(root: String) -> AsyncTask<Job> {
    read(move || async move { memory::tidy_now(&root).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn erase_memory(root: String) -> AsyncTask<Job> {
    change(move || async move { memory::purge(&root).await })
}

#[allow(clippy::redundant_closure, dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn hindsight_page() -> AsyncTask<Job> {
    read(|| hindsight::read())
}

#[allow(dead_code)]
/// `key` is the box's text; blank keeps the stored key. The promise gives what was saved.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn save_hindsight(settings: String, key: String) -> AsyncTask<Job> {
    read(move || async move {
        let settings = serde_json::from_str(&settings)
            .map_err(|_| "Those are not Hindsight settings.".to_owned())?;
        hindsight::save(settings, hindsight::key_change(&key)).await
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn test_hindsight(settings: String) -> AsyncTask<Job> {
    read(move || async move {
        let settings = serde_json::from_str(&settings)
            .map_err(|_| "Those are not Hindsight settings.".to_owned())?;
        hindsight::test(settings).await
    })
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn engine_page() -> Result<String> {
    json(&engine::read())
}

#[allow(dead_code)]
/// The promise gives what to say beside the button.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn save_engine(prefer: String, provider: String, model: String) -> AsyncTask<Job> {
    Job::task(move || {
        crate::runtime()?
            .block_on(engine::save(&prefer, &provider, &model))
            .map_err(failed)
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn test_engine() -> AsyncTask<Job> {
    Job::task(|| crate::runtime()?.block_on(engine::test()).map_err(failed))
}
