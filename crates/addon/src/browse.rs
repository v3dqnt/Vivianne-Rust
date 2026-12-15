//! The Files page.

use std::path::PathBuf;

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::panels::{browse, clipboard};

use crate::chat::{failed, json};
use crate::job::Job;
use crate::providers::read;

#[allow(dead_code)]
/// `expanded` is the folders that are open.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn file_tree(root: String, expanded: Vec<String>) -> AsyncTask<Job> {
    Job::task(move || {
        let expanded: Vec<PathBuf> = expanded.into_iter().map(PathBuf::from).collect();
        json(&browse::tree(&PathBuf::from(root), &expanded))
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn open_file(path: String) -> AsyncTask<Job> {
    Job::task(move || json(&browse::open(&PathBuf::from(path))))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn file_state(path: String) -> AsyncTask<Job> {
    read(move || async move { Ok(browse::state(&path).await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn open_apps() -> AsyncTask<Job> {
    Job::task(|| json(&browse::apps()))
}

#[allow(clippy::needless_pass_by_value, dead_code)]
/// Opens a file the agent made in the system's player, or shows it in its folder.
#[napi(catch_unwind)]
pub fn open_media(path: String, show_in_folder: bool) -> Result<()> {
    browse::open_media(std::path::Path::new(&path), show_in_folder).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn open_address(address: String) -> Result<()> {
    browse::open_address(&address).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn open_in_app(path: String, app: String) -> Result<()> {
    browse::open_in(&path, &app).map_err(failed)
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn copy_text(text: String) -> AsyncTask<Job> {
    Job::task(move || {
        clipboard::copy(&text)
            .map(|()| String::new())
            .map_err(failed)
    })
}
