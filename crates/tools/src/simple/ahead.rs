//! A spare set aside for a call, and what is said when a command that ran in one ended strangely.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use vivianne_sandbox::spawn::{self, Handle, Spec};

use super::ToolError;
use super::spare::{self, Reserved, Sent};

/// A spare set aside for the call. The command is not sent to it until the call is admitted, so a call that is refused
/// has run nothing.
#[derive(Default)]
pub(in crate::simple) struct Ahead {
    pub(in crate::simple) held: Mutex<Option<Reserved>>,
    /// The command went to a spare.
    pub(in crate::simple) warm: AtomicBool,
}

pub(in crate::simple) type Taken = Arc<Ahead>;

pub(in crate::simple) fn hold(taken: &Taken, reserved: Reserved) {
    *taken.held.lock().unwrap_or_else(PoisonError::into_inner) = Some(reserved);
}

pub(in crate::simple) fn reserved(taken: &Taken) -> Option<Reserved> {
    taken
        .held
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

/// Starts the command, in the spare set aside for it if there is one. What is said when a command handed to a spare was
/// lost is in the error; a spare that could not be reached is not used.
pub(in crate::simple) async fn begin(
    taken: &Taken,
    reserved: Option<Reserved>,
    spec: Spec,
) -> Result<Handle, ToolError> {
    if let Some(reserved) = reserved {
        match reserved.send().await {
            Sent::Running(launched) => {
                taken.warm.store(true, Ordering::SeqCst);
                return Ok(launched.attach(spec));
            }
            Sent::Lost(why) => return Err(ToolError::Failed(why)),
            Sent::Unused => {}
        }
    }
    spawn::spawn(spec).map_err(|e| ToolError::Failed(e.to_string()))
}

/// The exit code as the command line would give it: a spare's own code for a failed command is 1.
pub(in crate::simple) fn reported(warm: bool, exit_code: Option<i32>) -> Option<i32> {
    exit_code.map(|code| {
        if warm && code == spare::FAILED {
            1
        } else {
            code
        }
    })
}

/// What a command that ran in a spare and ended strangely may need said. The shell ending by a signal, or with nothing
/// said and a plain failure, is what a killed one looks like: the command may have partly run.
pub(in crate::simple) fn warm_note(
    warm: bool,
    exit_code: Option<i32>,
    silent: bool,
) -> Option<String> {
    match exit_code {
        Some(spare::NO_COMMAND | spare::NOT_SET_UP) if warm => Some(format!(
            "[the shell started ahead failed before running the command (exit {}); the command did not run]",
            exit_code.unwrap_or_default()
        )),
        None | Some(1) if warm && silent => Some(
            "[the command ended with no output in a shell started ahead of the call. If that is not what it should do, the shell may have been stopped and the command may have partly run: check what it did before running it again]".to_owned(),
        ),
        _ => None,
    }
}
