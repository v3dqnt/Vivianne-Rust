//! The host as a Node add-on, loaded into Bun beside GPUIX. Bindings only: every one hands on to `vivianne-host` and
//! turns a panic into a JavaScript error.

// The code `napi` generates for each binding calls into Node's C interface.
#![allow(unsafe_code)]
// Every `#[napi]` export is called from JavaScript, so Rust sees it unused; the napi ABI hands arguments over by value,
// returns `Result` for the wrapper, and keeps some methods on a class. These lints cannot be met without breaking that.
#![allow(
    dead_code,
    clippy::needless_pass_by_value,
    clippy::unnecessary_wraps,
    clippy::unused_self
)]

mod app;
mod automations;
mod browse;
mod characters;
mod chat;
mod connections;
mod controls;
mod developer;
mod diagnostics;
mod explore;
mod front;
mod history;
mod job;
mod machines;
mod memory;
mod operate;
mod pairing;
mod performance;
mod profile;
mod providers;
mod repository;
mod saved_machines;
mod settings;
mod source_control;
mod terminal;
mod theme;
mod trace;
mod usage;
mod voice;

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use napi::{Error, Result};
use napi_derive::napi;
use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Arc<Runtime>> = OnceLock::new();

/// The add-on's own runtime, so nothing waits on the drawing thread.
fn runtime() -> Result<Arc<Runtime>> {
    if let Some(runtime) = RUNTIME.get() {
        return Ok(runtime.clone());
    }
    let built = Arc::new(Runtime::new().map_err(|e| Error::from_reason(e.to_string()))?);
    Ok(RUNTIME.get_or_init(|| built).clone())
}

/// Opens the app's services. `helper_path` is the `viv-sandbox-run` program shipped beside the app; without it,
/// confined commands are refused on Windows.
#[napi(catch_unwind)]
pub fn start(helper_path: String) -> Result<()> {
    vivianne_host::services::install_crash_hook();
    let runtime = runtime()?;
    vivianne_host::services::use_sandbox_helper(PathBuf::from(helper_path));
    vivianne_host::services::init(&runtime);
    vivianne_host::saved::appearance::restore();
    vivianne_host::saved::layout_prefs::restore();
    Ok(())
}

/// Writes down a failure the interface caught instead of dying of it, so it can be read later in `~/.viv/agent/crashes/`.
#[napi(catch_unwind)]
pub fn record_crash(message: String, location: String, backtrace: String) {
    vivianne_host::services::record_crash(&message, &location, &backtrace);
}

/// Closes the services before the program ends. It waits for them.
#[napi(catch_unwind)]
pub fn shutdown() -> Result<()> {
    runtime()?.block_on(vivianne_host::services::shutdown());
    Ok(())
}
