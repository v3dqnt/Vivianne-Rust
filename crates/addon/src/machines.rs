//! The other machines: what Home shows of them, and what can be done on one from here.

use napi::Result;
use napi_derive::napi;
use vivianne_host::machines;

use crate::chat::{failed, json};

#[allow(dead_code)]
/// The saved machines as they are now, as JSON.
#[napi(catch_unwind)]
pub fn machines_list() -> Result<String> {
    json(&machines::list())
}

#[allow(dead_code)]
/// Whether the machines are on screen: only then do they stream run output and terminal screens.
#[napi(catch_unwind)]
pub fn machines_on_screen(on: bool) {
    machines::set_on_screen(on);
}

#[allow(clippy::needless_pass_by_value, dead_code)]
/// Starts a prompt on a machine. The new thread's id.
#[napi(catch_unwind)]
pub fn machine_run(machine: String, workspace: String, prompt: String) -> Result<String> {
    machines::run_prompt(&machine, &workspace, &prompt).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn machine_answer(machine: String, thread: String, id: String, allow: bool) -> Result<()> {
    machines::answer(&machine, &thread, &id, allow).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
/// Opens a terminal on a machine. Its id.
#[napi(catch_unwind)]
pub fn machine_open_pane(machine: String, workspace: String, command: String) -> Result<String> {
    machines::open_pane(&machine, &workspace, &command).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn machine_type(machine: String, pane: String, line: String) -> Result<()> {
    machines::type_into(&machine, &pane, &line).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn machine_close_pane(machine: String, pane: String) -> Result<()> {
    machines::close_pane(&machine, &pane).map_err(failed)
}
