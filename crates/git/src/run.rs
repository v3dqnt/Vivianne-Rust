//! One read of git: started, limited in time and size, and ended with everything it started when it is given up.

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use tokio::io::AsyncReadExt as _;
use tokio_util::sync::CancellationToken;
use vivianne_sandbox::spawn::{Output, SpawnError, Spec, spawn};

use crate::safe::read_env;

/// How much of git's complaint is kept.
const SAID: usize = 8 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GitError {
    #[error("Git was not found on this computer. Install it, then try again.")]
    Missing,
    #[error("This folder is not a Git repository.")]
    NotARepository,
    #[error("Git took too long to answer.")]
    Slow,
    #[error("Stopped.")]
    Stopped,
    #[error("There is too much here to read at once.")]
    TooLarge,
    #[error("That is not a commit.")]
    NotACommit,
    #[error("{0}")]
    Said(String),
}

impl From<GitError> for String {
    fn from(error: GitError) -> Self {
        error.to_string()
    }
}

/// How long a read may take and how much it may answer.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub time: Duration,
    pub bytes: usize,
}

/// What git answered. `cut` when it had more to say than the limit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub bytes: Vec<u8>,
    pub cut: bool,
}

/// Whether `text` is a full object id, so it can never be taken for an option or a range.
#[must_use]
pub fn is_oid(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Runs `git args` in `root` and answers what it wrote. Call it inside a tokio runtime.
pub async fn read<A: Into<OsString>>(
    root: &Path,
    args: impl IntoIterator<Item = A>,
    limits: Limits,
    stop: &CancellationToken,
) -> Result<Answer, GitError> {
    let mut line: Vec<OsString> = ["git", "--no-pager", "-c", "color.ui=false"]
        .map(OsString::from)
        .to_vec();
    line.extend(args.into_iter().map(Into::into));
    let mut start = Spec::new(line, root);
    start.env = read_env();
    start.stdout = Output::Pipe;
    start.stderr = Output::Collect {
        max_bytes: SAID,
        spill: None,
    };
    start.grace = Duration::from_millis(200);
    start.cancel = Some(stop.clone());
    let mut handle = spawn(start).map_err(|error| match error {
        SpawnError::NotFound(_) => GitError::Missing,
        other => GitError::Said(other.to_string()),
    })?;
    let Some(pipe) = handle.stdout.take() else {
        return Err(GitError::Said("Git could not be read.".to_owned()));
    };
    let work = async {
        let mut bytes = Vec::new();
        let most = u64::try_from(limits.bytes).unwrap_or(u64::MAX);
        let read = pipe
            .take(most.saturating_add(1))
            .read_to_end(&mut bytes)
            .await;
        if bytes.len() > limits.bytes {
            handle.terminate();
            bytes.truncate(limits.bytes);
            return Ok(Answer { bytes, cut: true });
        }
        read.map_err(|error| GitError::Said(error.to_string()))?;
        let ended = handle.done().await;
        if stop.is_cancelled() {
            return Err(GitError::Stopped);
        }
        if ended.exit_code == Some(0) {
            return Ok(Answer { bytes, cut: false });
        }
        let said = handle
            .read_stderr(0)
            .map(|read| read.text)
            .unwrap_or_default();
        Err(complaint(&said))
    };
    // Giving up drops the handle, which ends git and everything it started.
    tokio::time::timeout(limits.time, work)
        .await
        .unwrap_or(Err(GitError::Slow))
}

fn complaint(said: &str) -> GitError {
    if said.contains("not a git repository") {
        return GitError::NotARepository;
    }
    let line = said
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("fatal:") || line.starts_with("error:"))
        .or_else(|| said.lines().map(str::trim).find(|line| !line.is_empty()))
        .unwrap_or("Git could not do that.");
    let line = line
        .trim_start_matches("fatal:")
        .trim_start_matches("error:")
        .trim();
    GitError::Said(line.to_owned())
}
