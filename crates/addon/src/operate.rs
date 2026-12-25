//! Settings: the agent's browser and computer use.

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::settings::operate::{browser, computer};

use crate::chat::{failed, json};
use crate::job::Job;
use crate::providers::read;
use crate::settings::change;

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn browser_page() -> Result<String> {
    json(&browser::read())
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_browser(on: bool) -> AsyncTask<Job> {
    change(move || browser::set_enabled(on))
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn set_browser_auto(on: bool) {
    browser::set_auto(on);
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_browser_headed(on: bool) -> AsyncTask<Job> {
    change(move || browser::set_headed(on))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_browser_domains(domains: String) -> AsyncTask<Job> {
    change(move || async move { browser::set_allowed_domains(&domains).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_browser_yours(on: bool) -> AsyncTask<Job> {
    change(move || browser::set_yours(on))
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn choose_browser(name: String) {
    browser::choose(&name);
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn find_browser_release() -> AsyncTask<Job> {
    read(browser::find_release)
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn install_browser(version: String) -> AsyncTask<Job> {
    Job::task(move || {
        crate::runtime()?
            .block_on(browser::install(&version))
            .map_err(failed)
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn check_browser() -> AsyncTask<Job> {
    Job::task(|| crate::runtime()?.block_on(browser::check()).map_err(failed))
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn computer_page() -> Result<String> {
    json(&computer::read())
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_computer(on: bool) -> AsyncTask<Job> {
    change(move || computer::set_enabled(on))
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn set_computer_shortcut(keys: String) -> Result<()> {
    computer::set_shortcut(&keys).map_err(napi::Error::from_reason)
}

#[napi(catch_unwind)]
pub fn set_computer_auto(on: bool) {
    computer::set_auto(on);
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn find_computer_release() -> AsyncTask<Job> {
    read(computer::find_release)
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn install_computer(version: String) -> AsyncTask<Job> {
    Job::task(move || {
        crate::runtime()?
            .block_on(computer::install(&version))
            .map_err(failed)
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn check_computer() -> AsyncTask<Job> {
    Job::task(|| {
        crate::runtime()?
            .block_on(computer::check())
            .map_err(failed)
    })
}
