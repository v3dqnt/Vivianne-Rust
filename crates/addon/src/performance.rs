//! Frame times, the log, and a folder's dev server.

use std::path::PathBuf;

use napi::Result;
use napi_derive::napi;
use vivianne_host::panels::{dev_server, performance};

use crate::chat::{failed, json};

#[allow(dead_code)]
/// Frame intervals in milliseconds, summed up; `null` with fewer than two.
#[napi(catch_unwind)]
pub fn summarise_frames(intervals: Vec<f64>) -> Result<String> {
    #[allow(clippy::cast_possible_truncation)]
    let intervals: Vec<f32> = intervals.into_iter().map(|ms| ms as f32).collect();
    json(&performance::summarise(&intervals))
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn app_log() -> Result<String> {
    json(&performance::log())
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn clear_app_log() {
    performance::clear_log();
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn dev_server_state(folder: String) -> Result<String> {
    json(&dev_server::state(&PathBuf::from(folder)))
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn toggle_dev_server(folder: String) -> Result<()> {
    dev_server::toggle(&PathBuf::from(folder)).map_err(failed)
}
