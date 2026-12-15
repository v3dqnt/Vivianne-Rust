//! Settings, Connections. What is pasted to connect an app goes in and never comes back out.

use std::collections::HashMap;

use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::settings::connections;

use crate::chat::failed;
use crate::job::Job;
use crate::providers::read;
use crate::settings::change;

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn connections_page() -> AsyncTask<Job> {
    read(connections::list)
}

#[allow(dead_code)]
/// `fields` is a JSON object of what was pasted, empty for an app that signs in through the browser.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn connect_app(id: String, fields: String) -> AsyncTask<Job> {
    read(move || async move {
        let fields: HashMap<String, String> = serde_json::from_str(&fields)
            .map_err(|_| "Those are not the app's boxes.".to_owned())?;
        connections::connect(id, fields).await
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn cancel_connect() -> AsyncTask<Job> {
    change(connections::cancel)
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn disconnect_app(id: String) -> AsyncTask<Job> {
    change(move || connections::disconnect(id))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn app_icon(domain: String) -> AsyncTask<Job> {
    Job::task(move || {
        crate::runtime()?
            .block_on(connections::icon(&domain))
            .map_err(failed)
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn mcp_servers() -> AsyncTask<Job> {
    read(|| async { Ok(connections::servers().await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn add_mcp_server(typed: String) -> AsyncTask<Job> {
    read(move || async move { connections::add_server(&typed).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn remove_mcp_server(name: String) -> AsyncTask<Job> {
    change(move || async move { connections::remove_server(&name).await })
}
