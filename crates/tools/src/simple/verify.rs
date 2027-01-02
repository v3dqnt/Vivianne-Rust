//! `edit`'s `verify`: a command run right after the change, in the same call, with its result cut to what matters.
//!
//! It is the project's own check (a build, a test) and runs exactly as `shell` would, in the same sandbox mode: the
//! approval card for the edit shows the command, so approving the edit approves it. It never asks for more.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::Value;

use super::{Shell, SimpleOutput, ToolError, background};
use crate::economy::{budget::clip, compact, hydrate};

const DEFAULT_SECS: u64 = 60;
const MAX_SECS: u64 = 100;
/// What the check's result may take.
const RESULT_BYTES: usize = 3000;
/// What the source lines under a failure may take.
const SOURCE_BYTES: usize = 1200;
const ECHO_CHARS: usize = 120;

impl Shell {
    /// Runs `command` in the project folder as `shell` would in the standing mode, to the end or `secs`; the exit code
    /// and the output.
    async fn check(&self, command: &str, secs: u64) -> Result<(Option<i32>, String), ToolError> {
        let mode = self.confinement.get();
        let guard = super::guard(self.workspace.root(), mode)?;
        let argv = self.argv(command, mode)?;
        let call = background::Command {
            spare: background::Taken::default(),
            command,
            argv: argv.argv,
            start: self.workspace.root().to_path_buf(),
            mode,
            guard,
            denial_signatures: argv.denial_signatures,
            failure_signatures: argv.failure_signatures,
        };
        let out = background::foreground(call, Duration::from_secs(secs)).await?;
        let (head, body) = out.text.split_once('\n').unwrap_or((&out.text, ""));
        let code = head
            .strip_prefix("exit ")
            .and_then(|c| c.trim().parse().ok());
        Ok((code, body.to_owned()))
    }
}

/// The block `edit` adds under its own result for the `verify` in `args`; `None` when there is none.
pub(super) async fn run(shell: Option<&Shell>, root: &Path, args: &Value) -> Option<String> {
    let command = args["verify"].as_str()?.trim();
    if command.is_empty() {
        return None;
    }
    let echo = clip(&command.replace('\n', " "), ECHO_CHARS);
    let Some(shell) = shell else {
        return Some(format!("verify `{echo}`: not run (no shell here)"));
    };
    let secs = args["verify_timeout_secs"]
        .as_u64()
        .unwrap_or_else(|| shell.default_secs.load(Ordering::Relaxed).min(DEFAULT_SECS))
        .clamp(5, MAX_SECS);
    match shell.check(command, secs).await {
        Ok((code, body)) => Some(format!("verify `{echo}`: {}", summary(root, code, &body))),
        Err(e) => Some(format!("verify `{echo}`: not finished — {e}")),
    }
}

/// The lines at the end of a result that the tool added itself (a sandbox denial, something moved aside, a warning
/// about the shell), apart from the command's own output. They are not for shortening.
fn split_notes(body: &str) -> (&str, &str) {
    let mut start = body.len();
    for line in body.split_inclusive('\n').rev() {
        let text = line.trim();
        let ours = text.starts_with("[sandbox:")
            || text.starts_with("[the command ")
            || text.starts_with("[the shell ");
        if !(text.is_empty() || ours && text.ends_with(']')) {
            break;
        }
        start -= line.len();
    }
    let (body, notes) = body.split_at(start);
    (body, notes.trim())
}

/// `PASS` and what the run said in a line, or `FAIL (exit N)` with its error lines and the source they name. What the
/// tool itself added at the end stays whole, and is never counted as output that was fine.
fn summary(root: &Path, code: Option<i32>, body: &str) -> String {
    let (body, notes) = split_notes(body);
    let notes = if notes.is_empty() {
        String::new()
    } else {
        format!("\n{notes}")
    };
    let said = !notes.is_empty() && body.trim().is_empty();
    if code == Some(0) {
        let shown = if said {
            String::new()
        } else {
            format!("\n{}", compact::compact(body, true, RESULT_BYTES))
        };
        return format!("PASS{shown}{notes}");
    }
    let shown = if said {
        String::new()
    } else {
        format!("\n{}", compact::compact(body, false, RESULT_BYTES))
    };
    let code = code.map_or_else(|| "no exit code".to_owned(), |c| format!("exit {c}"));
    let source = hydrate::block(root, body, SOURCE_BYTES)
        .map(|b| format!("\n{b}"))
        .unwrap_or_default();
    format!("FAIL ({code}){shown}{source}{notes}")
}

/// `shell`'s own result as `compact` asks for it. A command that moved to the background, or timed out, is as it was.
pub(super) fn compacted(root: &Path, out: SimpleOutput) -> SimpleOutput {
    let Some((head, body)) = out.text.split_once('\n') else {
        return out;
    };
    let Some(code) = head
        .strip_prefix("exit ")
        .and_then(|c| c.trim().parse::<i32>().ok())
    else {
        return out;
    };
    SimpleOutput {
        text: summary(root, Some(code), body),
        details: out.details,
    }
}
