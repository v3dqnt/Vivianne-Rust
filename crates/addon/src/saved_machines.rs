//! Settings, Machines.

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::settings::machines;

use crate::chat::{failed, json};
use crate::job::Job;
use crate::providers::read;

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn saved_machines() -> Result<String> {
    json(&machines::list())
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn machine_address_problem(target: String) -> Option<String> {
    machines::target_problem(&target).map(str::to_owned)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn add_machine(target: String, label: String) -> Result<()> {
    machines::add(&target, &label).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_machine_enabled(id: String, on: bool) -> Result<()> {
    machines::set_enabled(&id, on).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn remove_machine(id: String) -> Result<()> {
    machines::remove(&id).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn reconnect_machine(id: String) {
    machines::reconnect(&id);
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn rename_machine(id: String, label: String) -> Result<()> {
    machines::rename(&id, &label).map_err(failed)
}

#[allow(dead_code)]
/// The hosts in `~/.ssh/config`, as JSON.
#[napi(catch_unwind)]
pub fn ssh_config_hosts() -> Result<String> {
    json(&machines::config_hosts())
}

#[allow(dead_code)]
/// Logs in to a machine and says where it stands, as JSON.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn check_machine(target: String, trust_new_key: bool) -> AsyncTask<Job> {
    read(move || async move { Ok(machines::check(&target, trust_new_key).await) })
}

#[allow(dead_code)]
/// Looks at a machine and gets viv ready to install there, as JSON. Nothing is changed.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn install_plan(target: String) -> AsyncTask<Job> {
    read(move || async move {
        machines::install_plan(&target)
            .await
            .and_then(|plan| serde_json::to_string(&plan).map_err(|e| e.to_string()))
    })
}

#[allow(dead_code)]
/// Installs what `install_plan` showed. Call it only after the person said yes to its question.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn install_viv(target: String) -> AsyncTask<Job> {
    read(move || async move { machines::install_run(&target).await })
}
