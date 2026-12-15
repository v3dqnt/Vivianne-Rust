//! The Providers page. Keys go in through here and never come back out.

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use serde::Serialize;
use vivianne_host::services::{self, Services};
use vivianne_host::settings::advisors;
use vivianne_host::settings::providers::{self, agents, custom, keys, media, routing};

use crate::chat::{failed, json};
use crate::job::Job;
use crate::settings::change;

#[allow(dead_code)]
fn open() -> std::result::Result<&'static Services, String> {
    services::get().ok_or_else(|| "The key store could not be opened.".to_owned())
}

/// Something read off the drawing thread, as JSON.
pub(crate) fn read<T, F>(work: impl FnOnce() -> F + Send + 'static) -> AsyncTask<Job>
where
    T: Serialize,
    F: std::future::Future<Output = std::result::Result<T, String>>,
{
    Job::task(move || json(&crate::runtime()?.block_on(work()).map_err(failed)?))
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn providers_page() -> AsyncTask<Job> {
    read(|| async { Ok(providers::page(&open()?.hub).await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn save_provider_key(provider: String, key: String) -> AsyncTask<Job> {
    change(move || async move { keys::save(&open()?.hub, &provider, &key).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn delete_provider_key(provider: String) -> AsyncTask<Job> {
    change(move || async move { keys::delete(&open()?.hub, &provider).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn key_pool(provider: String) -> AsyncTask<Job> {
    read(move || async move { Ok(keys::pool(&open()?.hub, &provider).await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn add_extra_key(provider: String, label: String, key: String) -> AsyncTask<Job> {
    change(move || async move { keys::add_extra(&open()?.hub, &provider, &label, &key).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn remove_extra_key(provider: String, key_id: String) -> AsyncTask<Job> {
    change(move || async move { keys::remove_extra(&open()?.hub, &provider, &key_id).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_key_order(provider: String, order: String) -> AsyncTask<Job> {
    change(move || async move { keys::set_strategy(&open()?.hub, &provider, &order).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn reset_key_cooldowns(provider: String) -> AsyncTask<Job> {
    change(move || async move { keys::reset_cooldowns(&open()?.hub, &provider).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn custom_providers() -> AsyncTask<Job> {
    read(|| async { Ok(custom::list().await) })
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn custom_formats() -> Result<String> {
    json(&custom::formats())
}

#[allow(dead_code)]
/// The promise gives the saved provider's id.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn save_custom_provider(form: String) -> AsyncTask<Job> {
    Job::task(move || {
        let form: custom::Form =
            serde_json::from_str(&form).map_err(|_| failed("That is not a provider form."))?;
        let hub = services::get().map(|s| &*s.hub);
        crate::runtime()?
            .block_on(custom::save(hub, form))
            .map_err(failed)
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn add_custom_model(provider: String, model: String, context: Option<u32>) -> AsyncTask<Job> {
    change(
        move || async move { custom::add_model(&provider, &model, context.map(u64::from)).await },
    )
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn remove_custom_model(provider: String, model: String) -> AsyncTask<Job> {
    change(move || async move { custom::remove_model(&provider, &model).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn remove_custom_provider(provider: String) -> AsyncTask<Job> {
    change(move || async move { custom::remove(&open()?.hub, &provider).await })
}

#[allow(dead_code)]
/// The media services (fal.ai, Higgsfield) and whether each has a key. Never the key.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn media_services() -> AsyncTask<Job> {
    read(|| async { Ok(media::list()) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn save_media_key(service: String, key: String) -> AsyncTask<Job> {
    change(move || async move { media::save(&open()?.hub, &service, &key).await })
}

#[allow(dead_code)]
/// The model picked for each media kind (none means that kind is off).
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn media_picks() -> AsyncTask<Job> {
    read(|| async { Ok(media::picks()) })
}

#[allow(dead_code)]
/// An empty `model` turns `kind` off.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_media_pick(kind: String, service: String, model: String) -> AsyncTask<Job> {
    change(move || async move { media::set_pick(&kind, &service, &model).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn delete_media_key(service: String) -> AsyncTask<Job> {
    change(move || async move { media::delete(&open()?.hub, &service).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn routing_page() -> AsyncTask<Job> {
    read(|| async { Ok(routing::read().await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn routing_models() -> AsyncTask<Job> {
    read(|| async { Ok(routing::models().await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_routing_switch(which: String, on: bool) -> AsyncTask<Job> {
    change(move || async move { routing::set_switch(&which, on).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_routing_model(slot: String, model: Option<String>) -> AsyncTask<Job> {
    change(move || async move { routing::set_model(&slot, model.as_deref()).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_routing_sorter(sorter: String) -> AsyncTask<Job> {
    change(move || async move { routing::set_sorter(&sorter).await })
}

#[allow(dead_code)]
/// Adds a condition (`at` empty) or changes the one at `at`.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_routing_condition(
    at: Option<u32>,
    when: String,
    model: String,
    thinking: Option<String>,
) -> AsyncTask<Job> {
    change(move || async move {
        routing::set_condition(at.map(|i| i as usize), &when, &model, thinking.as_deref()).await
    })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn remove_routing_condition(at: u32) -> AsyncTask<Job> {
    change(move || async move { routing::remove_condition(at as usize).await })
}

#[allow(dead_code)]
/// Whether a Jev key is saved, and how Laya stands. Never the key.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn routing_sorters() -> AsyncTask<Job> {
    read(|| async { Ok(routing::sorters().await) })
}

#[allow(dead_code)]
/// Saves the Jev key, or removes it when empty.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_jev_key(key: String) -> AsyncTask<Job> {
    change(move || async move { routing::set_jev_key(&open()?.hub, &key).await })
}

#[allow(dead_code)]
/// Starts installing Laya; `routingSorters` says how it goes.
#[napi(catch_unwind)]
pub fn install_laya() -> Result<()> {
    routing::install_laya(&*crate::runtime()?);
    Ok(())
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_laya_enabled(on: bool) -> AsyncTask<Job> {
    change(move || async move { routing::set_laya(on).await })
}

#[allow(dead_code)]
/// Where a request would be routed, for the page's try box.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn try_routing(text: String) -> AsyncTask<Job> {
    read(move || async move { Ok(routing::try_request(&text).await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn advisors_page() -> AsyncTask<Job> {
    read(|| async { Ok(advisors::read().await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_advisor(model: Option<String>) -> AsyncTask<Job> {
    change(move || async move { advisors::set_advisor(model.as_deref()).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn add_council_member(kind: String, value: String) -> AsyncTask<Job> {
    change(move || async move { advisors::add_member(&kind, &value).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn remove_council_member(kind: String, value: String) -> AsyncTask<Job> {
    change(move || async move { advisors::remove_member(&kind, &value).await })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn coding_agents() -> AsyncTask<Job> {
    read(|| async { Ok(agents::list().await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn check_agent(id: String, thorough: bool) -> AsyncTask<Job> {
    read(move || async move { Ok(agents::check(&id, thorough).await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn sign_in_agent(id: String, method: String) -> AsyncTask<Job> {
    read(move || async move { Ok(agents::sign_in(&id, &method).await) })
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn set_up_agent(id: String) -> AsyncTask<Job> {
    change(move || async move { agents::set_up(&id).await })
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn agent_progress(id: String) -> Option<String> {
    agents::progress(&id)
}

#[allow(dead_code)]
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn test_agent(id: String) -> AsyncTask<Job> {
    read(move || async move { agents::test(&id).await })
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn agent_log() -> Result<String> {
    json(&agents::log())
}

#[allow(dead_code)]
/// How many were running.
#[napi(catch_unwind)]
pub fn stop_agents() -> Result<u32> {
    let running = agents::stop_running(&open().map_err(failed)?.acp);
    Ok(u32::try_from(running).unwrap_or(u32::MAX))
}
