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
            // Windows PowerShell writes its output in the OEM code page unless told otherwise. Read-only mode runs it in
            // constrained language, which refuses that setting; there the runner sets the console's code page.
            // On a line of its own, so an error shows the command's line, not this one (the command is on line 2, here and in a spare).
            let text = if starts_the_script(command) {
                command.to_owned()
            } else {
                format!(
                    "if($ExecutionContext.SessionState.LanguageMode -eq 'FullLanguage'){{[Console]::OutputEncoding=[Text.Encoding]::UTF8}}\n{command}"
                )
            };
            [
                "powershell",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &text,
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

#[cfg(test)]
#[path = "short_tests.rs"]
mod short_tests;

/// Whether the command opens with `using`, `param` or `[CmdletBinding`, which PowerShell only accepts as a script's
/// first statement (after comments and blank lines). Such a command gets nothing put before it, and no spare.
pub(super) fn starts_the_script(command: &str) -> bool {
    let mut rest = command.trim_start();
    loop {
        if rest.starts_with('#') {
            rest = rest.split_once('\n').map_or("", |(_, r)| r).trim_start();
        } else if rest.starts_with("<#") {
            rest = rest.split_once("#>").map_or("", |(_, r)| r).trim_start();
        } else {
            break;
        }
    }
    let low = rest.to_lowercase();
    let word = |w: &str| {
        low.strip_prefix(w)
            .is_some_and(|r| r.starts_with(|c: char| c.is_whitespace() || c == '(') || r.is_empty())
    };
    word("using") || word("param") || low.starts_with("[cmdletbinding")
}
