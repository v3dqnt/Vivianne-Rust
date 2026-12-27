//! The Superbot page and Settings, Phone & devices. `allow_phone` and `set_phone_work` decide what may run on this
//! computer: only the person's own press in the window calls them.

use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::settings::devices;
use vivianne_host::superbot::{account_apps, known, page};
use vivianne_host::work;

use crate::job::Job;
use crate::providers::read;
use crate::settings::change;

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn devices_page() -> AsyncTask<Job> {
    read(|| async { Ok(devices::page().await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_phone_work(on: bool) -> AsyncTask<Job> {
    change(move || async move { work::turn(on) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_sync(on: bool) -> AsyncTask<Job> {
    change(move || async move { devices::set_sync(on) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn sync_now() -> AsyncTask<Job> {
    read(devices::sync_now)
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn remove_phone(id: String) -> AsyncTask<Job> {
    change(move || async move { devices::remove_phone(&id).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn allow_phone(id: String) -> AsyncTask<Job> {
    change(move || async move { devices::allow(&id).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_page() -> AsyncTask<Job> {
    read(|| async { Ok(page::page().await) })
}

/// The id of the conversation opened, as it is and not as JSON.
#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_open(id: Option<String>) -> AsyncTask<Job> {
    Job::task(move || {
        let runtime = crate::runtime()?;
        let _entered = runtime.enter();
        page::open(id.as_deref()).map_err(crate::chat::failed)
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_hand(thread: String, hand: String) -> AsyncTask<Job> {
    change(move || async move { page::set_hand(&thread, &hand) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_answer(work: String, ask: String, say: String) -> AsyncTask<Job> {
    change(move || async move { page::answer(&work, &ask, &say) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_stop(work: String) -> AsyncTask<Job> {
    change(move || async move { page::stop(&work) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_settle(work: String) -> AsyncTask<Job> {
    change(move || async move { page::settle(&work) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_memory(part: String) -> AsyncTask<Job> {
    read(move || async move { known::facts(&part).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_forget(part: String, id: String) -> AsyncTask<Job> {
    change(move || async move { known::forget(&part, &id).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_apps(query: String) -> AsyncTask<Job> {
    read(move || async move { Ok(account_apps::list(&query).await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_connect(app: String) -> AsyncTask<Job> {
    Job::task(move || {
        crate::runtime()?
            .block_on(account_apps::connect(&app))
            .map_err(crate::chat::failed)
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn superbot_disconnect(app: String) -> AsyncTask<Job> {
    change(move || async move { account_apps::disconnect(&app).await })
}
