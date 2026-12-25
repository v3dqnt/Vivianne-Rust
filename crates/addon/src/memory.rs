//! The Memory page. A project's memory is named by its folder.

use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::settings::memory;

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
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn search_memory(root: String, query: String) -> AsyncTask<Job> {
    read(move || async move { Ok(memory::search(&root, &query).await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn forget_one_memory(root: String, id: String) -> AsyncTask<Job> {
    change(move || async move { memory::forget(&root, &id).await })
}

#[allow(dead_code)]
/// `whose` is `you` or `project`.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn erase_memory(root: String, whose: String) -> AsyncTask<Job> {
    change(move || async move { memory::erase(&root, &whose).await })
}
