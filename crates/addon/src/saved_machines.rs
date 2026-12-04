//! Settings, Machines.

use napi::Result;
use napi_derive::napi;
use vivianne_host::settings::machines;

use crate::chat::{failed, json};

#[napi(catch_unwind)]
pub fn saved_machines() -> Result<String> {
    json(&machines::list())
}

#[napi(catch_unwind)]
pub fn machine_address_problem(target: String) -> Option<String> {
    machines::target_problem(&target).map(str::to_owned)
}

#[napi(catch_unwind)]
pub fn add_machine(target: String, label: String) -> Result<()> {
    machines::add(&target, &label).map_err(failed)
}

#[napi(catch_unwind)]
pub fn set_machine_enabled(id: String, on: bool) -> Result<()> {
    machines::set_enabled(&id, on).map_err(failed)
}

#[napi(catch_unwind)]
pub fn remove_machine(id: String) -> Result<()> {
    machines::remove(&id).map_err(failed)
}

#[napi(catch_unwind)]
pub fn reconnect_machine(id: String) {
    machines::reconnect(&id);
}
