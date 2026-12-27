#![allow(clippy::pedantic, missing_debug_implementations)] // stand-ins: mirror the original signatures
//! The stand-in `shell`, `write` and `edit` tools (run a command with a timeout, atomic write, exact
//! single-match edit), confined to the project folder (`Workspace`). Replaced by the original tools
//! (`bash`, `powershell`, ...) once those are copied.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_sandbox::confine;
use vivianne_sandbox::policy::{self, Guard, Mode, Policy};

use crate::builtin::{Tool, ToolResult};
use crate::confinement::Confinement;
use crate::jobs::Jobs;

mod background;
mod patching;

#[cfg(test)]
#[path = "simple/timeout_tests.rs"]
mod timeout_tests;

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("bad arguments: {0}")]
    BadArgs(String),
    #[error("{0}")]
    Failed(String),
}

pub struct SimpleOutput {
    pub text: String,
    pub details: Option<Value>,
}

impl SimpleOutput {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            details: None,
        }
    }
}

#[async_trait]
pub trait SimpleTool: Send + Sync {
    fn name(&self) -> &str;
    /// How long a call may run before the agent stops it; `None` leaves it to the tool.
    fn timeout(&self) -> Option<Duration> {
        None
    }
    async fn call(&self, args: &Value) -> Result<SimpleOutput, ToolError>;
}

#[async_trait]
impl<T: SimpleTool> Tool for T {
    fn name(&self) -> &str {
        SimpleTool::name(self)
    }

    fn timeout(&self) -> Option<Duration> {
        SimpleTool::timeout(self)
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        match self.call(args).await {
            Ok(out) => ToolResult {
                content: out.text,
                is_error: false,
                details: out.details,
            },
            Err(e) => ToolResult {
                content: e.to_string(),
                is_error: true,
                details: None,
            },
        }
    }
}

pub(crate) fn string_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, ToolError> {
    args[key]
        .as_str()
        .ok_or_else(|| ToolError::BadArgs(format!("`{key}` must be a string")))
}

/// Definitions for the stand-in tools.
pub fn definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "shell",
            "description": if cfg!(windows) {
                "Run a PowerShell command in the project folder. Returns exit code and output."
            } else {
                "Run a sh command in the project folder. Returns exit code and output."
            },
            "parameters": {
                "type": "object",
                "properties": {
                    "command": {"type": "string"},
                    "timeout_secs": {"type": "integer", "description": "default 120, max 600. On expiry the command moves to the background as a job instead of being killed."},
                    "run_in_background": {"type": "boolean", "description": "Run in the background and return a job id immediately (collect with job_output, stop with job_kill). No timeout applies."},
                    "compact": {"type": "boolean", "description": "For a build, test or lint run: a pass comes back as one line, a failure as its error lines with the source they name. Not for commands whose output you want to read."}
                },
                "required": ["command"]
            }
        }),
        json!({
            "name": "write",
            "description": "Write content to a file, creating it if it doesn't exist. This REPLACES the file's entire content: use it to create new files or rewrite one wholesale. A file that uses CRLF line endings stays that way. Its result lists new errors a running language server finds in the file, and says when it checked and found none. If it says nothing about the file, nothing checked it: run the project's own build or test with shell, or call diagnostics. To change part of an existing file, use edit instead.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Relative path of the file"},
                    "content": {"type": "string", "description": "Content to write (always the complete file, UTF-8)"},
                    "create_only": {"type": "boolean", "description": "Refuse if the file already exists, so a new file never replaces one by mistake"}
                },
                "required": ["path", "content"]
            }
        }),
        json!({
            "name": "edit",
            "description": "Replace text in a file. Each old_string must match the file's content EXACTLY, including indentation, and must appear exactly once (include enough surrounding lines to make it unique), unless replace_all is set. To make several changes in one file at once, pass edits: they apply in order, and if any one cannot be made none is. The result shows what was taken out and put in, and lists new errors a running language server finds in the file, and says when it checked and found none. If it says nothing about the file, nothing checked it: pass verify, or run the build with shell. When an old_string is not found or matches more than once, the error says where and what is really written there.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Relative path of the file"},
                    "verify": {"type": "string", "description": "A shell command (the project's build or test) run right after the edit, as shell would; its result comes back in this call, a pass as one line and a failure as the error lines with the source around them"},
                    "verify_timeout_secs": {"type": "integer", "description": "default 60, max 100"},
                    "old_string": {"type": "string", "description": "Exact existing text to replace (must be unique in the file)"},
                    "new_string": {"type": "string", "description": "New content to insert"},
                    "replace_all": {"type": "boolean", "description": "Change every occurrence of old_string, not only a unique one"},
                    "edits": {"type": "array", "description": "Several replacements in this file, instead of old_string and new_string", "items": {"type": "object", "properties": {"old_string": {"type": "string"}, "new_string": {"type": "string"}}, "required": ["old_string", "new_string"]}}
                },
                "required": ["path"]
            }
        }),
    ]
}

// ── The folder the tools may touch ───────────────────────────────────────

#[derive(Debug, Clone)]
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolve `path` for writing: it must stay inside the workspace.
    /// The name is checked first, then where it really lands: a link inside the project that leads out is refused.
    pub fn resolve(&self, path: &str) -> Result<PathBuf, ToolError> {
        let resolved = normalize(&self.root.join(path));
        let outside = || {
            ToolError::Failed(format!(
                "`{path}` is outside the workspace. Only files under `{}` can be used.",
                self.root.display()
            ))
        };
        if !resolved.starts_with(&self.root) {
            return Err(outside());
        }
        let real_root = self.root.canonicalize().ok();
        let real_near = resolved.ancestors().find_map(|p| p.canonicalize().ok());
        match (real_root, real_near) {
            (Some(root), Some(near)) if !near.starts_with(&root) => Err(outside()),
            _ => Ok(resolved),
        }
    }

    /// `path` as shown to the model and the UI: relative to the workspace when it is inside.
    #[must_use]
    pub fn display(&self, path: &Path) -> String {
        let shown = path.strip_prefix(&self.root).unwrap_or(path);
        let text = shown.to_string_lossy().replace('\\', "/");
        if text.is_empty() {
            ".".to_owned()
        } else {
            text
        }
    }
}

fn normalize(path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                resolved.pop();
            }
            Component::CurDir => {}
            other => resolved.push(other),
        }
    }
    resolved
}

#[cfg(test)]
mod workspace_tests {
    use super::*;

    fn ws() -> Workspace {
        Workspace::new(&std::env::temp_dir().join("viv-ws"))
    }

    #[test]
    fn relative_paths_stay_inside() {
        assert!(ws().resolve("src/a.rs").unwrap().ends_with("src/a.rs"));
        assert!(ws().resolve("./x/../y").unwrap().ends_with("y"));
    }

    #[test]
    fn parent_escapes_are_refused() {
        assert!(ws().resolve("../secret").is_err());
        assert!(ws().resolve("a/../../secret").is_err());
    }

    #[test]
    fn absolute_paths_outside_are_refused() {
        let outside = std::env::temp_dir().join("elsewhere");
        assert!(ws().resolve(outside.to_str().unwrap()).is_err());
    }

    #[test]
    fn display_is_relative_with_forward_slashes() {
        let w = ws();
        assert_eq!(w.display(&w.root().join("src").join("a.rs")), "src/a.rs");
        assert_eq!(w.display(w.root()), ".");
    }
}

// ── shell ────────────────────────────────────────────────────────────────

pub(crate) const DEFAULT_TIMEOUT_SECS: u64 = 120;
const MAX_TIMEOUT_SECS: u64 = 600;
const MAX_OUTPUT_BYTES: usize = 64 * 1024;

/// The timeout of a shell call: the call's `timeout_secs`, or `default` when it gives none; never over the maximum.
#[must_use]
pub(crate) fn requested_secs(args: &Value, default: u64) -> u64 {
    args["timeout_secs"]
        .as_u64()
        .unwrap_or(default)
        .min(MAX_TIMEOUT_SECS)
}

#[derive(Debug)]
pub struct Shell {
    economy: crate::economy::Switch,
    workspace: Workspace,
    confinement: Confinement,
    jobs: Option<Jobs>,
    /// The default timeout, in seconds; shared so the toolbox that owns this shell can change it.
    default_secs: Arc<AtomicU64>,
}

impl Shell {
    #[must_use]
    pub fn new(workspace: Workspace) -> Self {
        Self {
            economy: crate::economy::Switch::default(),
            workspace,
            confinement: Confinement::default(),
            jobs: None,
            default_secs: Arc::new(AtomicU64::new(DEFAULT_TIMEOUT_SECS)),
        }
    }

    /// The default timeout is the one `secs` holds (the settings' `shellTimeoutSecs`).
    #[must_use]
    pub fn with_default_timeout(mut self, secs: Arc<AtomicU64>) -> Self {
        self.default_secs = secs;
        self
    }

    #[must_use]
    pub fn confined(mut self, confinement: Confinement) -> Self {
        self.confinement = confinement;
        self
    }

    /// Follows the experiment's switch: `compact` is honoured only while it is on.
    #[must_use]
    pub fn with_economy(mut self, switch: crate::economy::Switch) -> Self {
        self.economy = switch;
        self
    }

    /// Lets commands run as background jobs, and move there when they outlast their timeout.
    #[must_use]
    pub fn with_jobs(mut self, jobs: Jobs) -> Self {
        self.jobs = Some(jobs);
        self
    }
}

#[async_trait]
impl SimpleTool for Shell {
    fn name(&self) -> &str {
        "shell"
    }

    async fn call(&self, args: &Value) -> Result<SimpleOutput, ToolError> {
        let command = string_arg(args, "command")?;
        let secs = requested_secs(args, self.default_secs.load(Ordering::Relaxed))
            .clamp(5, MAX_TIMEOUT_SECS);
        // Where the command starts: the working directory the toolbox gave it, if that is inside the project.
        let start = args["cwd"]
            .as_str()
            .and_then(|dir| self.workspace.resolve(dir).ok())
            .filter(|dir| dir.is_dir());
        let start = start.unwrap_or_else(|| self.workspace.root().to_path_buf());
        // A call that asked to go wider was approved by the person before it reached here.
        let standing = self.confinement.get();
        let mode = self
            .confinement
            .asked("shell", args)
            .map_err(ToolError::BadArgs)?
            .unwrap_or(standing);
        let argv = self.argv(command, mode)?;
        let guard = guard(self.workspace.root(), mode)?;
        let call = background::Command {
            guard,
            command,
            argv: argv.argv,
            start,
            mode,
            denial_signatures: argv.denial_signatures,
            failure_signatures: argv.failure_signatures,
        };
        let limit = Duration::from_secs(secs);
        let background = args["run_in_background"].as_bool() == Some(true);
        let out = match &self.jobs {
            Some(jobs) => background::run(jobs, call, limit, background).await,
            None if background => Err(ToolError::Failed(
                "background jobs are unavailable here".to_owned(),
            )),
            None => background::foreground(call, limit).await,
        }?;
        Ok(
            if self.economy.is_on() && args["compact"].as_bool() == Some(true) {
                verify::compacted(self.workspace.root(), out)
            } else {
                out
            },
        )
    }
}

impl Shell {
    /// The platform's shell running `command`, wrapped for `mode`. A mode this machine cannot enforce is refused.
    fn argv(&self, command: &str, mode: Mode) -> Result<ShellArgv, ToolError> {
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
}

/// Watches the protected folders a confined command might create.
pub(crate) fn guard(root: &Path, mode: Mode) -> Result<Arc<Guard>, ToolError> {
    if mode == Mode::DangerFullAccess {
        policy::note_unconfined();
        return Ok(Arc::default());
    }
    let root = std::path::absolute(root).map_err(failed)?;
    let wanted = Policy::new(mode, &root, &[]).map_err(failed)?;
    Ok(Arc::new(wanted.guard().map_err(failed)?))
}

/// What the model is told when something it made was moved aside.
pub(crate) fn moved_note(moved: &[PathBuf]) -> Option<String> {
    (!moved.is_empty()).then(|| {
        let names: Vec<String> = moved.iter().map(|p| p.display().to_string()).collect();
        format!(
            "[sandbox: a protected folder was created and has been moved aside to {}; to create it for real, ask to run the command with wider sandbox_permissions]",
            names.join(", ")
        )
    })
}

struct ShellArgv {
    argv: Vec<String>,
    denial_signatures: &'static [&'static str],
    failure_signatures: &'static [&'static str],
}

/// Keep the tail: errors and results are at the end.
fn truncate(mut text: String) -> String {
    if text.len() > MAX_OUTPUT_BYTES {
        let mut cut = text.len() - MAX_OUTPUT_BYTES;
        while !text.is_char_boundary(cut) {
            cut += 1;
        }
        text = format!("[...earlier output dropped]\n{}", &text[cut..]);
    }
    text
}

#[cfg(test)]
mod shell_tests {
    use super::*;
    use crate::builtin::Tool;

    fn shell() -> Shell {
        Shell::new(Workspace::new(&std::env::temp_dir()))
    }

    #[tokio::test]
    async fn runs_a_command_and_reports_exit_code() {
        let out = shell().execute(&json!({"command": "echo hello"}), "").await;
        assert!(!out.is_error);
        assert!(out.content.starts_with("exit 0"), "{}", out.content);
        assert!(out.content.contains("hello"), "{}", out.content);
        assert_eq!(out.details.unwrap()["exit_code"], 0);
    }

    #[tokio::test]
    async fn missing_command_is_an_error_result() {
        assert!(shell().execute(&json!({}), "").await.is_error);
    }

    #[test]
    fn long_output_keeps_the_tail() {
        let text = format!("{}END", "x".repeat(MAX_OUTPUT_BYTES * 2));
        let cut = truncate(text);
        assert!(cut.ends_with("END"));
        assert!(cut.len() < MAX_OUTPUT_BYTES + 100);
    }
}

// ── write and edit ───────────────────────────────────────────────────────

/// Under `read-only` no file is changed. Writes are already kept inside the project, which is what
/// `workspace-write` allows.
fn writable(confinement: &Confinement, path: &Path) -> Result<(), ToolError> {
    let protected = |part: Component<'_>| {
        policy::PROTECTED
            .iter()
            .any(|name| part.as_os_str().eq_ignore_ascii_case(name))
    };
    if confinement.get() == Mode::WorkspaceWrite && path.components().any(protected) {
        return Err(ToolError::Failed(format!(
            "{} is protected while the sandbox is on. The user can change the sandbox setting.",
            path.display()
        )));
    }
    if confinement.get() == Mode::ReadOnly {
        return Err(ToolError::Failed(format!(
            "{} The user can change the sandbox setting.",
            policy::denial_marker(Mode::ReadOnly)
        )));
    }
    Ok(())
}

/// `text`, and under it what the language server says is new and wrong in the file just written, when it says
/// anything within half a second or says it has not answered yet (so silence never reads as clean).
async fn commit(
    path: &Path,
    content: &str,
    summary: String,
    root: &Path,
) -> Result<String, ToolError> {
    if let Some(dir) = path.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(failed)?;
    }
    crate::files::guard::write_atomic_within(root, path, content.as_bytes())
        .await
        .map_err(failed)?;
    let found = crate::lsp::manager::post_edit_block(
        &path.display().to_string(),
        &root.display().to_string(),
    )
    .await;
    // The server may reformat what was written, so the file is noted as read after that.
    crate::files::guard::observe(path);
    Ok(patching::joined(summary, found))
}

/// Text the model was shown with a secret hidden must not be written back with the marker where the key was.
fn no_marker(text: &str) -> Result<(), ToolError> {
    if text.contains(crate::secrets::MARKER) {
        return Err(ToolError::Failed(format!(
            "the text holds {}, which stands for a key that was hidden from you; the real value is still in the file, so leave that part out and change the rest with edit",
            crate::secrets::MARKER
        )));
    }
    Ok(())
}

fn failed(e: impl std::fmt::Display) -> ToolError {
    ToolError::Failed(e.to_string())
}

#[derive(Debug)]
pub struct WriteFile(Workspace, Confinement);

impl WriteFile {
    #[must_use]
    pub fn new(ws: Workspace) -> Self {
        Self(ws, Confinement::default())
    }

    #[must_use]
    pub fn confined(mut self, confinement: Confinement) -> Self {
        self.1 = confinement;
        self
    }
}

#[async_trait]
impl SimpleTool for WriteFile {
    fn name(&self) -> &str {
        "write"
    }

    fn timeout(&self) -> Option<Duration> {
        Some(crate::builtin::FILE_TOOL_LIMIT)
    }

    async fn call(&self, args: &Value) -> Result<SimpleOutput, ToolError> {
        let path = self.0.resolve(string_arg(args, "path")?)?;
        // Judged from the project down: the project itself may sit under a folder of one of these names.
        writable(&self.1, path.strip_prefix(self.0.root()).unwrap_or(&path))?;
        let content = string_arg(args, "content")?;
        no_marker(content)?;
        let _held = crate::files::guard::lock(&path).await;
        crate::files::guard::check_fresh(&path, &self.0.display(&path))
            .map_err(ToolError::Failed)?;
        let old = tokio::fs::read_to_string(&path).await.ok();
        if args["create_only"].as_bool().unwrap_or(false) && path.exists() {
            return Err(ToolError::Failed(format!(
                "{} already exists; create_only was set",
                self.0.display(&path)
            )));
        }
        let (content, kept) = old.map_or((content.to_owned(), false), |old| {
            patching::in_the_files_style(&old, content)
        });
        let note = if kept {
            " (kept the file's line endings)"
        } else {
            ""
        };
        let text = commit(
            &path,
            &content,
            format!("wrote {} bytes{note}", content.len()),
            self.0.root(),
        )
        .await?;
        Ok(SimpleOutput {
            text,
            details: Some(json!({"path": self.0.display(&path), "bytes": content.len()})),
        })
    }
}

#[derive(Debug)]
pub struct EditFile(
    Workspace,
    Confinement,
    Option<Shell>,
    crate::economy::Switch,
);

impl EditFile {
    #[must_use]
    pub fn new(ws: Workspace) -> Self {
        Self(
            ws,
            Confinement::default(),
            None,
            crate::economy::Switch::default(),
        )
    }

    /// Lets a call's `verify` run, while the experiment's switch is on: the shell it runs in, held to the same sandbox
    /// mode as `shell`. The switch also turns on the where-is-it errors and the longer time limit.
    #[must_use]
    pub fn with_verify(mut self, shell: Shell, switch: crate::economy::Switch) -> Self {
        self.2 = Some(shell);
        self.3 = switch;
        self
    }

    #[must_use]
    pub fn confined(mut self, confinement: Confinement) -> Self {
        self.1 = confinement;
        self
    }
}

#[async_trait]
impl SimpleTool for EditFile {
    fn name(&self) -> &str {
        "edit"
    }

    /// The edit itself is quick; the rest is room for a `verify` command.
    fn timeout(&self) -> Option<Duration> {
        let room = if self.3.is_on() { 100 } else { 0 };
        Some(crate::builtin::FILE_TOOL_LIMIT + Duration::from_secs(room))
    }

    async fn call(&self, args: &Value) -> Result<SimpleOutput, ToolError> {
        let path = self.0.resolve(string_arg(args, "path")?)?;
        // Judged from the project down: the project itself may sit under a folder of one of these names.
        writable(&self.1, path.strip_prefix(self.0.root()).unwrap_or(&path))?;
        let pairs = patching::pairs_of(args)?;
        for (old, new) in &pairs {
            no_marker(old)?;
            no_marker(new)?;
        }
        let _held = crate::files::guard::lock(&path).await;
        crate::files::guard::check_fresh(&path, &self.0.display(&path))
            .map_err(ToolError::Failed)?;
        let text = tokio::fs::read_to_string(&path).await.map_err(failed)?;
        let (edited, made, account) = patching::apply(
            &text,
            &pairs,
            args["replace_all"].as_bool().unwrap_or(false),
            self.3.is_on(),
        )?;
        let summary = format!(
            "edited {}: {made} replacement(s)\n{account}",
            self.0.display(&path)
        );
        let mut text = commit(&path, &edited, summary, self.0.root()).await?;
        if self.3.is_on()
            && let Some(block) = verify::run(self.2.as_ref(), self.0.root(), args).await
        {
            text = format!("{text}\n{block}");
        }
        let mut details = json!({"path": self.0.display(&path), "replacements": made});
        if let [(old, new)] = pairs.as_slice() {
            details["old"] = json!(old);
            details["new"] = json!(new);
        }
        Ok(SimpleOutput {
            text,
            details: Some(details),
        })
    }
}

mod near;
mod verify;

#[cfg(test)]
#[path = "simple/verify_tests.rs"]
mod verify_tests;

#[cfg(test)]
#[path = "simple/file_tests.rs"]
mod file_tests;

#[cfg(test)]
#[path = "simple/confined_tests.rs"]
mod confined_tests;
