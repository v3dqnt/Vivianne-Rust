//! The standing file mode of one toolbox, shared by `shell`, `write` and `edit`. The default is `danger-full-access`
//! (no confinement). A confined mode that this machine cannot enforce refuses the command; it never runs it unconfined.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use serde_json::Value;
use vivianne_sandbox::policy::{Mode, Policy, check_escalation_args};

/// The file modes, under the name the surfaces use (they have a `Mode` of their own).
pub use vivianne_sandbox::policy::Mode as SandboxMode;

/// The mode's name as a person reads it.
#[must_use]
pub fn label(mode: Mode) -> &'static str {
    match mode {
        Mode::ReadOnly => "Read Only",
        Mode::WorkspaceWrite => "Workspace Write",
        Mode::DangerFullAccess => "Full access",
    }
}

/// One line on what it holds.
#[must_use]
pub fn hint(mode: Mode) -> &'static str {
    match mode {
        Mode::ReadOnly => "Commands and edits may read, and write nothing.",
        Mode::WorkspaceWrite => "Commands and edits may write only inside the project.",
        Mode::DangerFullAccess => "Commands and edits may write anywhere you can.",
    }
}

/// Whether this machine can hold a confined mode. Without it, a confined mode refuses every command. May start a
/// process: call it off the UI thread.
#[must_use]
pub fn enforceable() -> bool {
    vivianne_sandbox::confine::usable_backend().is_some()
}

#[derive(Debug, Clone, Default)]
pub struct Confinement(Arc<AtomicU8>);

impl Confinement {
    pub fn set(&self, mode: Mode) {
        let code = match mode {
            Mode::DangerFullAccess => 0,
            Mode::ReadOnly => 1,
            Mode::WorkspaceWrite => 2,
        };
        self.0.store(code, Ordering::Relaxed);
    }

    #[must_use]
    pub fn get(&self) -> Mode {
        match self.0.load(Ordering::Relaxed) {
            1 => Mode::ReadOnly,
            2 => Mode::WorkspaceWrite,
            _ => Mode::DangerFullAccess,
        }
    }

    #[must_use]
    pub fn is_confined(&self) -> bool {
        self.get() != Mode::DangerFullAccess
    }

    /// The mode one `shell` call asks to run as, when it asks to go wider than the standing one. Such a call needs
    /// the person's approval whatever the approval mode is.
    pub fn asked(&self, name: &str, args: &Value) -> Result<Option<Mode>, String> {
        if name != "shell" {
            return Ok(None);
        }
        let text = |key: &str| args[key].as_str();
        let asked = check_escalation_args(text("sandbox_permissions"), text("justification"))
            .map_err(|e| e.to_string())?;
        let current = self.get();
        match asked {
            Some(mode) if mode == current => Ok(None),
            Some(mode) if current.wider().contains(&mode) => Ok(Some(mode)),
            Some(mode) => Err(format!(
                "sandbox escalation to \"{}\" is not strictly wider than this call's current \"{}\" mode",
                mode.as_str(),
                current.as_str()
            )),
            None => Ok(None),
        }
    }

    /// [`asked`](Self::asked), and a read of a path outside the project from a thread that is confined: leaving the
    /// project is leaving what workspace-write and read-only mean, so the person is asked whatever the approval mode
    /// is. A thread with full access has already chosen to read anywhere.
    pub fn asked_in(&self, project: &Path, name: &str, args: &Value) -> Result<Option<Mode>, String> {
        if self.is_confined() && READS.contains(&name) {
            let path = args["path"].as_str().unwrap_or("");
            if !path.is_empty() && crate::simple::Workspace::new(project).resolve(path).is_err() {
                return Ok(Some(Mode::DangerFullAccess));
            }
        }
        self.asked(name, args)
    }

    /// What the model is told when a mode is standing.
    #[must_use]
    pub fn describe(&self, workspace: &Path) -> Option<String> {
        if !self.is_confined() {
            return None;
        }
        let absolute = std::path::absolute(workspace).ok()?;
        Policy::new(self.get(), &absolute, &[])
            .ok()
            .map(|p| p.describe())
    }
}

/// The tools that read a path the model names.
const READS: [&str; 4] = ["read", "ls", "grep", "glob"];

/// Lets this program run confined commands on Windows, where it is its own sandbox runner. Call it first in `main`:
/// a start that asks for the runner does that and exits.
pub fn run_sandbox_helper_if_asked() {
    vivianne_sandbox::runner::run_if_asked();
}

/// Names the program that confines commands on Windows, for an app that is not its own runner (one hosted by another
/// runtime). `false`, and nothing named, if there is no such file: confined commands are then refused.
pub fn use_sandbox_helper(program: std::path::PathBuf) -> bool {
    let there = program.is_file();
    if there {
        vivianne_sandbox::runner::use_helper(program);
    }
    there
}

/// A configured mode by name. A name that is not a mode means the person meant to restrict: read-only, with why.
#[must_use]
pub fn mode_from_setting(value: Option<&str>) -> (Mode, Option<String>) {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => (Mode::DangerFullAccess, None),
        Some(text) => Mode::parse(text).map_or_else(
            || {
                (
                    Mode::ReadOnly,
                    Some(format!("sandbox: `{text}` is not read-only, workspace-write or danger-full-access; using read-only")),
                )
            },
            |mode| (mode, None),
        ),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_path_is_judged_where_it_will_be_run_from() {
        let project = std::env::temp_dir().join(format!("viv-judged-{}", std::process::id()));
        std::fs::create_dir_all(project.join("a")).unwrap();
        std::fs::create_dir_all(project.join("a2")).unwrap();
        let wd = crate::workdir::WorkingDirectory::new(&project);
        wd.enter("a").unwrap();
        let c = Confinement::default();
        c.set(Mode::ReadOnly);
        let raw = json!({ "path": "../a2/f.txt" });
        // Against the project's root alone this looks like a way out; from where the agent is it is inside.
        assert_eq!(c.asked_in(&project, "read", &raw), Ok(Some(Mode::DangerFullAccess)));
        assert_eq!(c.asked_in(&project, "read", &wd.localize("read", &raw)), Ok(None));
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn a_confined_thread_asks_before_reading_outside_the_project() {
        let project = std::env::temp_dir().join(format!("viv-reads-{}", std::process::id()));
        std::fs::create_dir_all(&project).unwrap();
        let c = Confinement::default();
        // Full access has chosen to read anywhere.
        assert_eq!(c.asked_in(&project, "read", &json!({ "path": "../elsewhere.txt" })), Ok(None));
        for mode in [Mode::ReadOnly, Mode::WorkspaceWrite] {
            c.set(mode);
            let outside = c.asked_in(&project, "read", &json!({ "path": "../elsewhere.txt" }));
            assert_eq!(outside, Ok(Some(Mode::DangerFullAccess)), "{mode:?}");
            assert_eq!(c.asked_in(&project, "grep", &json!({ "path": "/" })), Ok(Some(Mode::DangerFullAccess)));
            assert_eq!(c.asked_in(&project, "read", &json!({ "path": "src/a.rs" })), Ok(None));
            assert_eq!(c.asked_in(&project, "read", &json!({})), Ok(None));
            // Only the tools that read a named path are held to it.
            assert_eq!(c.asked_in(&project, "code_search", &json!({ "path": "../x" })), Ok(None));
        }
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn only_a_strictly_wider_request_with_a_reason_asks_to_escalate() {
        let c = Confinement::default();
        assert_eq!(c.get(), Mode::DangerFullAccess);
        c.set(Mode::ReadOnly);
        let ask = json!({ "command": "x", "sandbox_permissions": "workspace-write", "justification": "save" });
        assert_eq!(c.asked("shell", &ask), Ok(Some(Mode::WorkspaceWrite)));
        assert_eq!(c.asked("read", &ask), Ok(None));
        assert!(
            c.asked(
                "shell",
                &json!({ "sandbox_permissions": "workspace-write" })
            )
            .is_err()
        );
        c.set(Mode::DangerFullAccess);
        assert!(
            c.asked("shell", &ask).is_err(),
            "narrower is not honoured silently"
        );
    }

    #[test]
    fn an_unknown_setting_restricts_rather_than_opens() {
        assert_eq!(mode_from_setting(None), (Mode::DangerFullAccess, None));
        assert_eq!(
            mode_from_setting(Some("workspace-write")).0,
            Mode::WorkspaceWrite
        );
        let (mode, warning) = mode_from_setting(Some("readonly"));
        assert_eq!(mode, Mode::ReadOnly);
        assert!(warning.is_some());
    }
}
