//! Running a `shell` command: in the foreground, as a background job, or in the foreground until its timeout and a
//! job after that.
//!
//! Port of the job half of `@deepseek-ai/dsh-tool-bash` (`index.ts`, `background.ts`).

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio_util::sync::CancellationToken;
use vivianne_sandbox::confine;
use vivianne_sandbox::output::{Collected, Spill};
use vivianne_sandbox::policy::{self, Guard, Mode};
use vivianne_sandbox::spawn::{self, Handle, Output, Spec};

use super::spare::{self, Reserved, Sent};

use super::{MAX_OUTPUT_BYTES, SimpleOutput, ToolError, truncate};
use crate::jobs::{
    JobChannel, JobHandle, JobHooks, JobOutcome, JobOutputSource, JobSourceRead, JobSpec,
    JobStatus, Jobs,
};

/// A job's whole stream is kept on disk up to this size, so what falls out of memory can still be read.
const SPILL_BYTES: u64 = 64 * 1024 * 1024;

#[path = "ahead.rs"]
mod ahead;
pub(in crate::simple) use ahead::{Taken, hold};
use ahead::{begin, reported, reserved, warm_note};

#[derive(Clone)]
pub(super) struct Command<'a> {
    pub spare: Taken,
    pub command: &'a str,
    pub argv: Vec<String>,
    pub start: PathBuf,
    pub mode: Mode,
    pub denial_signatures: &'static [&'static str],
    pub failure_signatures: &'static [&'static str],
    pub guard: Arc<Guard>,
}

impl Command<'_> {
    fn spec(&self, spill: Option<Spill>) -> Spec {
        let mut spec = Spec::new(self.argv.clone(), self.start.clone());
        // One stream each; the collector keeps the end, where errors and results are.
        let keep = || Output::Collect {
            max_bytes: MAX_OUTPUT_BYTES,
            spill: spill.clone(),
        };
        spec.stdout = keep();
        spec.stderr = keep();
        spec
    }

    fn result(
        &self,
        exit_code: Option<i32>,
        stdout: Option<Collected>,
        stderr: Option<Collected>,
    ) -> SimpleOutput {
        let mut text = String::new();
        let mut dropped = false;
        let mut kept = Vec::new();
        for stream in [&stdout, &stderr].into_iter().flatten() {
            dropped |= stream.truncated;
            text.push_str(&stream.text);
            kept.extend(
                stream
                    .spill_path
                    .iter()
                    .map(|path| path.display().to_string()),
            );
        }
        if dropped {
            let note = if kept.is_empty() {
                "[...earlier output dropped]\n".to_owned()
            } else {
                format!(
                    "[...earlier output dropped; full output: {}]\n",
                    kept.join(", ")
                )
            };
            text.insert_str(0, &note);
        }
        let silent = text.trim().is_empty();
        let warm = self.spare.warm.load(Ordering::SeqCst);
        let (raw, exit_code) = (exit_code, reported(warm, exit_code));
        let mut text = format!("exit {}\n{}", exit_code.unwrap_or(-1), truncate(text));
        let errors = stderr.map(|s| s.text).unwrap_or_default();
        let note = sandbox_note(
            self.mode,
            self.denial_signatures,
            self.failure_signatures,
            exit_code,
            &errors,
        );
        let warm = warm_note(warm, raw, silent);
        for note in [note, warm, super::moved_note(&self.guard.release())]
            .into_iter()
            .flatten()
        {
            text.push('\n');
            text.push_str(&note);
        }
        SimpleOutput {
            text,
            details: Some(json!({"command": self.command, "exit_code": exit_code})),
        }
    }
}

fn timed_out(limit: Duration) -> ToolError {
    ToolError::Failed(format!("timed out after {}s", limit.as_secs()))
}

/// The command with a deadline that kills it.
pub(super) async fn foreground(
    call: Command<'_>,
    limit: Duration,
) -> Result<SimpleOutput, ToolError> {
    let held = reserved(&call.spare);
    let mut handle = begin(&call.spare, held, call.spec(None)).await?;
    // Dropping the handle (a cancelled turn) ends the command and everything it started.
    if !handle.wait_for_exit(limit).await {
        handle.terminate();
        handle.wait_for_exit(Duration::from_secs(5)).await;
        return Err(match super::moved_note(&call.guard.release()) {
            Some(note) => {
                ToolError::Failed(format!("timed out after {}s\n{note}", limit.as_secs()))
            }
            None => timed_out(limit),
        });
    }
    let exit_code = handle.done().await.exit_code;
    let (stdout, stderr) = handle.collected();
    Ok(call.result(exit_code, stdout, stderr))
}

/// What a confined command's end says about the sandbox: its runner failed (nothing ran), or it denied something.
fn sandbox_note(
    mode: Mode,
    denials: &[&str],
    failures: &[&str],
    exit_code: Option<i32>,
    errors: &str,
) -> Option<String> {
    if confine::runner_failure(exit_code, errors, failures).is_some() {
        return Some(format!(
            "[sandbox: the sandbox runner itself failed under {} mode — the command did not run; this is a sandbox problem, not a command failure]",
            mode.as_str()
        ));
    }
    confine::denied(exit_code, errors, denials).then(|| {
        format!(
            "{}\n{}",
            policy::denial_marker(mode),
            policy::escalation_hint("command")
        )
    })
}

/// What the job and the call that started it both look at.
#[derive(Default)]
struct Process {
    handle: Option<Handle>,
    not_started: Option<String>,
}

type Slot = Arc<Mutex<Process>>;

fn lock(slot: &Slot) -> MutexGuard<'_, Process> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Stream {
    slot: Slot,
    errors: bool,
}

impl JobOutputSource for Stream {
    fn channel(&self) -> Option<JobChannel> {
        Some(if self.errors {
            JobChannel::Stderr
        } else {
            JobChannel::Stdout
        })
    }

    fn read(&self, from_byte: u64) -> JobSourceRead {
        let process = lock(&self.slot);
        let read = process.handle.as_ref().and_then(|handle| {
            if self.errors {
                handle.read_stderr(from_byte)
            } else {
                handle.read_stdout(from_byte)
            }
        });
        read.map_or_else(
            || JobSourceRead {
                next_offset: from_byte,
                ..JobSourceRead::default()
            },
            |read| JobSourceRead {
                text: read.text,
                next_offset: read.next_offset,
                lossy: read.lossy,
                spill_path: read.spill_path.map(|path| path.display().to_string()),
            },
        )
    }
}

/// The job that runs `call`: it spawns when the registry admits it, and its kill ends the whole process tree.
fn job(call: &Command<'_>, slot: &Slot, jobs: &Jobs) -> JobSpec {
    // Without a folder there is no spill file; the output kept in memory is unaffected.
    let spill = jobs.spill_dir().map(|dir| Spill {
        max_bytes: SPILL_BYTES,
        dir,
    });
    let mut spec = call.spec(spill);
    let stop = CancellationToken::new();
    spec.cancel = Some(stop.clone());
    let (mode, signatures, failures) = (call.mode, call.denial_signatures, call.failure_signatures);
    let guard = Arc::clone(&call.guard);
    let taken = Arc::clone(&call.spare);
    let source = |errors| {
        Box::new(Stream {
            slot: Arc::clone(slot),
            errors,
        }) as Box<dyn JobOutputSource>
    };
    let into = Arc::clone(slot);
    let run = move |_: JobHandle| {
        let cancel = {
            let stop = stop.clone();
            Arc::new(move |_: Option<&str>| stop.cancel())
        };
        let watch = {
            let (into, guard, stop) = (Arc::clone(&into), Arc::clone(&guard), stop.clone());
            let warm = Arc::clone(&taken);
            move |handle: Handle| -> futures::future::BoxFuture<'static, JobOutcome> {
                let exited = handle.exited();
                lock(&into).handle = Some(handle);
                let (into, guard, stop, warm) = (
                    Arc::clone(&into),
                    Arc::clone(&guard),
                    stop.clone(),
                    Arc::clone(&warm),
                );
                Box::pin(async move {
                    let ended = exited.await;
                    let killed = stop.is_cancelled();
                    let hot = warm.warm.load(Ordering::SeqCst);
                    let code = reported(hot, ended.exit_code);
                    let mut detail = match (killed, ended.signal, code) {
                        (true, Some(signal), _) => format!("signal: {signal}"),
                        (true, None, _) => "killed before exit".to_owned(),
                        (false, _, code) => format!("exit code: {}", code.unwrap_or(-1)),
                    };
                    let (out, errors) = lock(&into)
                        .handle
                        .as_ref()
                        .map(|handle| handle.collected())
                        .map(|(o, e)| (o.map(|s| s.text), e.map(|s| s.text)))
                        .unwrap_or_default();
                    let silent = out.as_deref().unwrap_or_default().trim().is_empty()
                        && errors.as_deref().unwrap_or_default().trim().is_empty();
                    let errors = errors.unwrap_or_default();
                    let note = sandbox_note(mode, signatures, failures, code, &errors);
                    let warm = warm_note(hot, ended.exit_code, silent);
                    for note in [
                        note.filter(|_| !killed),
                        warm,
                        super::moved_note(&guard.release()),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        detail.push_str("; ");
                        detail.push_str(&note.replace('\n', " "));
                    }
                    JobOutcome {
                        status: if killed {
                            JobStatus::Killed
                        } else {
                            JobStatus::Completed
                        },
                        detail: Some(detail),
                        result: None,
                    }
                })
            }
        };
        let failed = {
            let into = Arc::clone(&into);
            move |why: String| -> futures::future::BoxFuture<'static, JobOutcome> {
                lock(&into).not_started = Some(why.clone());
                Box::pin(async move { JobOutcome::failed(why) })
            }
        };
        // The job is admitted by now. A command for a spare is sent only here, inside the running job, so a call the
        // registry refused has run nothing.
        let done: futures::future::BoxFuture<'static, JobOutcome> = match reserved(&taken) {
            Some(held) => {
                let taken = Arc::clone(&taken);
                Box::pin(async move {
                    match begin(&taken, Some(held), spec).await {
                        Ok(handle) => watch(handle).await,
                        Err(error) => failed(error.to_string()).await,
                    }
                })
            }
            None => match spawn::spawn(spec) {
                Ok(handle) => watch(handle),
                Err(error) => failed(error.to_string()),
            },
        };
        JobHooks { done, cancel }
    };
    JobSpec {
        kind: "bash".to_owned(),
        label: call.command.to_owned(),
        owner: None,
        output_limit_bytes: None,
        output: vec![source(false), source(true)],
        run: Box::new(run),
    }
}

/// A turn stopped while its command was still in the foreground takes the command with it.
struct StopWithCall<'a> {
    jobs: &'a Jobs,
    id: &'a str,
    armed: bool,
}

impl Drop for StopWithCall<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.jobs.mark_killed(self.id);
            let _ = self
                .jobs
                .registry()
                .kill(self.id, None, Some("tool call aborted"));
            // The model never saw the id: the record goes once the process has.
            let (jobs, id) = (self.jobs.clone(), self.id.to_owned());
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                runtime.spawn(async move {
                    let _ = jobs
                        .registry()
                        .wait(&id, Duration::from_secs(60), None)
                        .await;
                    let _ = jobs.registry().remove(&id, None);
                });
            }
        }
    }
}

pub(super) async fn run(
    jobs: &Jobs,
    call: Command<'_>,
    limit: Duration,
    background: bool,
) -> Result<SimpleOutput, ToolError> {
    let slot = Slot::default();
    let failed = |e: crate::jobs::JobError| ToolError::Failed(e.to_string());
    if background {
        // A command that is nothing but empty cannot label a job.
        let id = jobs
            .registry()
            .start(job(&call, &slot, jobs))
            .map_err(failed)?;
        if let Some(why) = lock(&slot).not_started.clone() {
            return Err(ToolError::Failed(why));
        }
        return Ok(SimpleOutput {
            text: format!("started background job {id}"),
            details: Some(json!({"command": call.command, "job_id": id})),
        });
    }
    let (id, waiting) = match jobs.registry().start_waited(job(&call, &slot, jobs)) {
        Ok(started) => started,
        // No room for another job: the command still runs, under the deadline kill.
        Err(error) => {
            log::warn!("shell: not registered as a job, running in the foreground: {error}");
            return foreground(call, limit).await;
        }
    };
    let mut stop = StopWithCall {
        jobs,
        id: &id,
        armed: true,
    };
    let view = waiting.wait(limit).await;
    stop.armed = false;
    if !view.status.is_terminal() {
        // Still going: it stays as a job, and what it has said so far is read now so `job_output` carries on from it.
        let read = jobs.registry().read(&id, None).map_err(failed)?;
        let mut text = crate::jobs::delta(
            &read.chunks,
            read.lossy,
            read.job.output.spill_paths.as_deref(),
        );
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!(
            "[still running after {}s; moved to background job {id}]",
            limit.as_secs()
        ));
        return Ok(SimpleOutput {
            text: truncate(text),
            details: Some(json!({"command": call.command, "job_id": id})),
        });
    }
    // The model never saw the id, so the record goes with this result.
    jobs.registry().remove(&id, None).map_err(failed)?;
    let process = lock(&slot);
    if let Some(why) = &process.not_started {
        return Err(ToolError::Failed(why.clone()));
    }
    let Some(handle) = &process.handle else {
        return Err(ToolError::Failed(
            view.detail
                .as_deref()
                .map_or_else(|| crate::jobs::status_line(&view), str::to_owned),
        ));
    };
    let exit_code = handle.outcome().and_then(|ended| ended.exit_code);
    let (stdout, stderr) = handle.collected();
    Ok(call.result(exit_code, stdout, stderr))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::super::{Shell, Workspace};
    use crate::builtin::Tool;
    use crate::jobs::{JobOutput, Jobs};

    fn shell(jobs: &Jobs) -> Shell {
        Shell::new(Workspace::new(&std::env::temp_dir())).with_jobs(jobs.clone())
    }

    async fn output(jobs: &Jobs, id: &str) -> String {
        JobOutput(jobs.clone())
            .execute(&json!({"job_id": id, "wait": true}), "")
            .await
            .content
    }

    fn id_of(details: Option<Value>) -> String {
        details.expect("details")["job_id"]
            .as_str()
            .expect("a job")
            .to_owned()
    }

    #[tokio::test]
    async fn a_quick_command_answers_as_before_and_leaves_no_job() {
        let jobs = Jobs::default();
        let out = shell(&jobs)
            .execute(&json!({"command": "echo hello"}), "")
            .await;
        assert!(
            out.content.starts_with("exit 0") && out.content.contains("hello"),
            "{}",
            out.content
        );
        assert!(jobs.registry().list(None).is_empty());
    }

    #[tokio::test]
    async fn a_background_command_returns_at_once_and_its_output_is_collected_later() {
        let jobs = Jobs::default();
        let out = shell(&jobs)
            .execute(
                &json!({"command": "echo later", "run_in_background": true}),
                "",
            )
            .await;
        assert!(
            out.content.starts_with("started background job bash-"),
            "{}",
            out.content
        );
        let read = output(&jobs, &id_of(out.details)).await;
        assert!(
            read.contains("later") && read.ends_with("[status: completed, exit code: 0]"),
            "{read}"
        );
    }

    #[tokio::test]
    async fn a_command_that_outlasts_its_timeout_goes_on_as_a_job() {
        let jobs = Jobs::default();
        let command = if cfg!(windows) {
            "echo first; Start-Sleep -Seconds 8; echo second"
        } else {
            "echo first; sleep 8; echo second"
        };
        let out = shell(&jobs)
            .execute(&json!({"command": command, "timeout_secs": 5}), "")
            .await;
        assert!(
            out.content.contains("first") && out.content.contains("moved to background job"),
            "{}",
            out.content
        );
        let read = output(&jobs, &id_of(out.details)).await;
        assert!(read.contains("second") && !read.contains("first"), "{read}");
    }

    #[tokio::test]
    async fn a_turn_stopped_during_a_command_ends_it() {
        let jobs = Jobs::default();
        let command = if cfg!(windows) {
            "Start-Sleep -Seconds 60"
        } else {
            "sleep 60"
        };
        let (tool, args) = (shell(&jobs), json!({"command": command}));
        // Dropping the call's future is how a turn is stopped.
        assert!(
            tokio::time::timeout(
                std::time::Duration::from_millis(1500),
                tool.execute(&args, "")
            )
            .await
            .is_err()
        );
        // Ended, and gone: the model never had its id.
        for _ in 0..100 {
            if jobs.registry().list(None).is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert!(jobs.registry().list(None).is_empty());
    }
}

#[cfg(test)]
mod note_tests {
    use super::*;

    #[test]
    fn a_failed_runner_is_not_reported_as_a_denial() {
        let note = |errors: &str| {
            sandbox_note(
                Mode::ReadOnly,
                &["is denied."],
                &["viv-sandbox-run: "],
                Some(127),
                errors,
            )
        };
        let broken = note("viv-sandbox-run: no token, access is denied.").expect("noted");
        assert!(broken.contains("did not run"), "{broken}");
        let denied = note("Access to the path is denied.").expect("noted");
        assert_eq!(
            denied.lines().next(),
            Some(policy::denial_marker(Mode::ReadOnly).as_str())
        );
        assert_eq!(note("boom"), None);
    }
}
