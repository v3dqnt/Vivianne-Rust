//! Settings, Automations: automations and scheduled tasks.

use napi::Result;
use napi_derive::napi;
use vivianne_host::settings::tasks::{self, form};
use vivianne_host::settings::{automations, schedules};

use crate::chat::{failed, json};

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn automations_page() -> Result<String> {
    json(&automations::list())
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_automation(id: String, on: bool) -> Result<()> {
    automations::set_enabled(&id, on).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn delete_automation(id: String) -> Result<()> {
    automations::delete(&id).map_err(failed)
}

#[allow(dead_code)]
fn form_of(text: &str) -> Result<form::Form> {
    serde_json::from_str(text).map_err(|_| failed("That is not a task form."))
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn tasks_page(state: Option<String>, query: String) -> Result<String> {
    json(&schedules::list(state.as_deref(), &query).map_err(failed)?)
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn task_choices() -> Result<String> {
    json(&form::choices())
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn open_task(id: Option<String>) -> Result<String> {
    json(&schedules::open(id.as_deref()).map_err(failed)?)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn task_savable(form: String) -> Result<bool> {
    schedules::savable(&form_of(&form)?).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn save_task(form: String) -> Result<String> {
    json(&schedules::save(&form_of(&form)?).map_err(failed)?)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn review_task(form: String) -> Result<String> {
    json(&schedules::review(&form_of(&form)?).map_err(failed)?)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_task_active(id: String, active: bool, seen: i64) -> Result<()> {
    schedules::set_active(&id, active, seen).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn run_task(id: String) {
    tasks::run_now(&id);
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn delete_task(id: String) -> Result<()> {
    schedules::delete(&id).map_err(failed)
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn clear_ended_tasks() -> Result<u32> {
    let cleared = schedules::clear_ended().map_err(failed)?;
    Ok(u32::try_from(cleared).unwrap_or(u32::MAX))
}
