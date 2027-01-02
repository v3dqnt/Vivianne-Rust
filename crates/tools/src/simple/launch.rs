//! How a shell call is started: the platform's shell wrapped for the sandbox mode, and the spare that waits for the
//! next one.

use std::time::Duration;

use vivianne_sandbox::confine;
use vivianne_sandbox::policy::{Mode, Policy};

use super::{Shell, ToolError, failed, spare};

pub(super) struct ShellArgv {
    pub(super) argv: Vec<String>,
    pub(super) denial_signatures: &'static [&'static str],
    pub(super) failure_signatures: &'static [&'static str],
}

impl Shell {
    /// The platform's shell running `command`, wrapped for `mode`. A mode this machine cannot enforce is refused.
    pub(super) fn argv(&self, command: &str, mode: Mode) -> Result<ShellArgv, ToolError> {
        let plain: Vec<String> = if cfg!(windows) {
            [
                "powershell",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                command,
            ]
            .map(str::to_owned)
            .to_vec()
        } else {
            ["sh", "-c", command].map(str::to_owned).to_vec()
        };
        if mode == Mode::DangerFullAccess {
            return Ok(ShellArgv {
                argv: plain,
                denial_signatures: &[],
                failure_signatures: &[],
            });
        }
        let root = std::path::absolute(self.workspace.root()).map_err(failed)?;
        let wanted = Policy::new(mode, &root, &[]).map_err(failed)?;
        let confined = confine::confine(&plain, &wanted).map_err(failed)?;
        Ok(ShellArgv {
            argv: confined.argv,
            denial_signatures: confined.denial_signatures,
            failure_signatures: confined.failure_signatures,
        })
    }

    /// Keeps the next call's PowerShell started and waiting (Windows; elsewhere nothing changes), so a call returns in
    /// tens of milliseconds, not hundreds. A spare serves one call and only one run under the same sandbox.
    #[must_use]
    pub fn with_spare(self) -> Self {
        self.with_spare_idle(spare::IDLE)
    }

    /// [`Self::with_spare`], retiring an unused spare after `idle`.
    #[must_use]
    pub fn with_spare_idle(mut self, idle: Duration) -> Self {
        self.spare = cfg!(windows).then(|| spare::SpareSlot::new(idle));
        self
    }

    /// Waits `gap` between setting a spare aside and sending it the command (for tests).
    #[doc(hidden)]
    #[must_use]
    pub fn with_spare_gap(mut self, gap: Duration) -> Self {
        self.spare = self.spare.map(|slot| slot.with_gap(gap));
        self
    }

    /// The process id of the spare that is waiting, if one is.
    #[must_use]
    pub fn spare_pid(&self) -> Option<u32> {
        self.spare.as_ref().and_then(spare::SpareSlot::waiting)
    }

    pub(super) fn spare_plan(&self, mode: Mode) -> Option<spare::Plan> {
        (mode != Mode::ReadOnly).then_some(())?; // read-only is constrained language: cold
        Some(spare::Plan {
            mode,
            argv: self.argv(&spare::bootstrap(), mode).ok()?.argv,
            root: std::path::absolute(self.workspace.root()).ok()?,
        })
    }
}
