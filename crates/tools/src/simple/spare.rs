//! A PowerShell started before it is needed. Starting one takes about 400 ms on Windows, so after a call finishes the
//! next one's shell is started and held: it has run a warm-up command, said it is ready, and waits for one line of
//! input. It serves one call and is never reused, so nothing a call leaves (variables, functions, environment,
//! folder) reaches the next.
//!
//! A spare is only used for a call whose sandbox would be exactly the one the spare was started under: the mode, the
//! writable folders, the helper, the environment and which protected folders existed (and which ones) must all be the
//! same at the claim as at the start. Anything else retires it and the call runs cold.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWriteExt as _};
use vivianne_sandbox::env::child_env;
use vivianne_sandbox::identity::{self, Id};
use vivianne_sandbox::policy::{Mode, PROTECTED, Policy};
use vivianne_sandbox::spawn::{Input, Launched, Output, Spec, launch};

use crate::confinement::Confinement;

/// How many spares one program holds at once, however many shells it has.
const MOST: usize = 4;
/// How long a spare waits for a call before it is retired.
pub(crate) const IDLE: Duration = Duration::from_mins(5);
/// How long a retiring spare has to finish on its own (the runner removes its private folder) before it is killed.
const GRACE: Duration = Duration::from_secs(3);
/// How long a new spare has to say it is ready.
const WARM_LIMIT: Duration = Duration::from_secs(20);
const READY: &str = "@@VIV-READY@@";
/// The bootstrap's own exit codes when it ran nothing: no command arrived, or it could not be read or its folder set.
pub(super) const NO_COMMAND: i32 = 90;
pub(super) const NOT_SET_UP: i32 = 91;
/// What the bootstrap exits with when the command ran and failed; it is reported as 1, as `powershell -Command` gives.
/// A plain 1 from a spare is then a process that was stopped.
pub(super) const FAILED: i32 = 101;

/// The program a spare runs. It holds no user data. It runs a warm-up command, says it is ready on both streams, then
/// reads three lines: the folder, the command (both base64) and `END`. Anything else, including the end of input, and
/// it runs nothing. The exit code is what `powershell -Command` gives: 1 when the last statement failed (a command
/// that did not parse counts as failed).
pub(super) fn bootstrap() -> String {
    format!(
        "$global:__vok=$false; iex ('echo warm'+[char]10+';$global:__vok=$?')|Out-Default; \
         [Console]::Out.Write('{READY}'); [Console]::Out.Flush(); [Console]::Error.Write('{READY}'); [Console]::Error.Flush(); \
         $__a=[Console]::In.ReadLine(); $__b=[Console]::In.ReadLine(); $__c=[Console]::In.ReadLine(); \
         if($__c -ne 'END'){{exit {NO_COMMAND}}}; \
         try{{ $__u=[Text.Encoding]::UTF8; $__d=$__u.GetString([Convert]::FromBase64String($__a)); \
         $__t=$__u.GetString([Convert]::FromBase64String($__b)); \
         Set-Location -LiteralPath $__d -ErrorAction Stop; [Environment]::CurrentDirectory=$__d }}catch{{ exit {NOT_SET_UP} }}; \
         $global:__vok=$false; iex ($__t+[char]10+';$global:__vok=$?')|Out-Default; if(!$global:__vok){{exit {FAILED}}}"
    )
}

/// What a spare would be started as now: the bootstrap's argv under `mode` (which carries the runner, the writable
/// folders and the mode), and the project folder.
#[derive(Clone, Debug)]
pub(super) struct Plan {
    pub mode: Mode,
    pub argv: Vec<String>,
    pub root: PathBuf,
}

/// Everything about the sandbox a spare was started under. Equal at the claim and at the start, or it is not used.
#[derive(Debug, PartialEq, Eq)]
struct Key {
    mode: Mode,
    argv: Vec<String>,
    env: BTreeMap<OsString, OsString>,
    /// Each writable folder and each protected name in it, with the identity of what is there (none when nothing is).
    places: Vec<(PathBuf, Option<Id>)>,
}

impl Key {
    /// `None` when something it has to record cannot be read: that call runs cold.
    fn of(plan: &Plan) -> Option<Self> {
        let mut places = Vec::new();
        let roots = Policy::new(plan.mode, &plan.root, &[])
            .ok()?
            .workspace_roots()
            .ok()?;
        for root in roots {
            places.push((root.clone(), Some(identity::of(&root).ok()?)));
            for name in PROTECTED {
                let inside = root.join(name);
                let id = if inside.symlink_metadata().is_ok() {
                    Some(identity::of(&inside).ok()?)
                } else {
                    None
                };
                places.push((inside, id));
            }
        }
        Some(Self {
            mode: plan.mode,
            argv: plan.argv.clone(),
            env: child_env(&BTreeMap::new()),
            places,
        })
    }
}

/// One of the few spares a program may hold; given back when the process is gone.
#[derive(Debug)]
struct Permit;

static LIVE: AtomicUsize = AtomicUsize::new(0);

impl Permit {
    fn take() -> Option<Self> {
        LIVE.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
            (n < MOST).then_some(n + 1)
        })
        .ok()
        .map(|_| Self)
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

#[derive(Debug)]
struct Spare {
    launched: Launched,
    key: Key,
    id: u64,
    permit: Permit,
}

#[derive(Debug, Default)]
struct State {
    spare: Option<Spare>,
    filling: bool,
    closed: bool,
    issued: u64,
}

/// What asking for a spare came to.
pub(super) enum Claim {
    /// Run the call cold.
    Cold,
    /// A spare is set aside for the call. Nothing has been sent to it: that waits until the call is admitted.
    Reserved(Box<Reserved>),
}

/// A spare held for one call, with what it will be sent. Dropped unused, it is retired.
#[derive(Debug)]
pub(super) struct Reserved {
    launched: Option<Launched>,
    permit: Option<Permit>,
    payload: String,
    /// What it must still be right for when the command is sent, which is later than when it was set aside.
    recheck: Option<Recheck>,
}

#[derive(Debug)]
struct Recheck {
    key: Key,
    plan: Plan,
    standing: Confinement,
    gap: Duration,
}

/// What handing the call to its spare came to.
pub(super) enum Sent {
    /// The command is running in the spare.
    Running(Box<Launched>),
    /// Nothing reached it, so nothing started: run the call cold.
    Unused,
    /// Part of the call reached it and then the process failed: it may have started, so it is not run again.
    Lost(String),
}

impl Reserved {
    fn new(launched: Launched, permit: Permit, start: &Path, command: &str) -> Self {
        let line = |text: &str| STANDARD.encode(text);
        Self {
            launched: Some(launched),
            permit: Some(permit),
            payload: format!(
                "{}\n{}\nEND\n",
                line(start.to_str().unwrap_or_default()),
                line(&format!("\n{command}"))
            ),
            recheck: None,
        }
    }

    /// Whether the sandbox it was started under is still the one the call would get. The call may have waited to be
    /// admitted since, and a protected folder may have appeared or the mode been switched meanwhile.
    async fn still_right(&self) -> bool {
        let Some(check) = &self.recheck else {
            return true;
        };
        if !check.gap.is_zero() {
            tokio::time::sleep(check.gap).await;
        }
        check.standing.get() == check.plan.mode && Key::of(&check.plan).as_ref() == Some(&check.key)
    }

    /// Gives the spare its command and closes its input.
    pub(super) async fn send(mut self) -> Sent {
        if !self.still_right().await {
            return Sent::Unused;
        }
        let (Some(mut launched), permit) = (self.launched.take(), self.permit.take()) else {
            return Sent::Unused;
        };
        drop(permit);
        let Some(mut input) = launched.stdin.take().filter(|_| !launched.has_exited()) else {
            return Sent::Unused;
        };
        let bytes = self.payload.as_bytes();
        // Until a byte has gone nothing has started, so a spare that cannot take it is simply not used.
        let lost = |e: &dyn std::fmt::Display| {
            Sent::Lost(format!(
                "the shell stopped while the command was being handed to it ({e}); it may have started, and it was not run again. Check what it did before running it again"
            ))
        };
        let n = match input.write(bytes).await {
            Ok(n @ 1..) => n,
            Ok(0) => return Sent::Unused,
            // An error may come after bytes went: only a process known to be gone certainly got none.
            Err(e) if launched.has_exited() => {
                return {
                    let _ = e;
                    Sent::Unused
                };
            }
            Err(e) => return lost(&e),
        };
        if let Err(e) = input.write_all(&bytes[n..]).await {
            return lost(&e);
        }
        if let Err(e) = input.flush().await {
            return lost(&e);
        }
        drop(input);
        Sent::Running(Box::new(launched))
    }
}

impl Drop for Reserved {
    fn drop(&mut self) {
        if let (Some(launched), Some(permit)) = (self.launched.take(), self.permit.take()) {
            retire(launched, permit);
        }
    }
}

/// The spare of one shell: at most one, single-use.
#[derive(Debug)]
pub(super) struct SpareSlot {
    state: Arc<Mutex<State>>,
    idle: Duration,
    gap: Duration,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends a process nobody will use: it is asked to finish, then killed if it has not within the grace period. Without a
/// runtime to wait in, it is killed at once (the runner's private temporary folder may then stay behind).
fn retire(launched: Launched, permit: Permit) {
    let work = async move {
        launched.retire(GRACE).await;
        drop(permit);
    };
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(work);
    }
}

/// Whether a command may go through a spare. `return`, `$input`, `$MyInvocation` and `Write-Error` behave differently
/// in a script run from text than in a command line, so those run cold.
fn eligible(command: &str, start: &Path) -> bool {
    let low = command.to_lowercase();
    !command.trim().is_empty()
        && !command.contains('\0')
        && start.to_str().is_some()
        && start.is_dir()
        && !super::launch::starts_the_script(command)
        && !["return", "$input", "$myinvocation", "write-error"]
            .iter()
            .any(|word| low.contains(word))
}

/// Reads until `mark` ends what has been read, so everything before it (the warm-up's output) is gone.
async fn until_ready(pipe: &mut (impl AsyncRead + Unpin)) -> bool {
    let (mut seen, mut buf) = (Vec::new(), [0_u8; 1024]);
    while !seen.ends_with(READY.as_bytes()) {
        match pipe.read(&mut buf).await {
            Ok(n @ 1..) => seen.extend_from_slice(&buf[..n]),
            _ => return false,
        }
    }
    true
}

/// A started spare that has said it is ready, or nothing.
async fn start(plan: &Plan) -> Option<(Launched, Key, Permit)> {
    let permit = Permit::take()?;
    // The folders are looked at before the process starts, so a change after is a difference.
    let key = Key::of(plan)?;
    let mut spec = Spec::new(plan.argv.clone(), std::env::temp_dir());
    spec.stdin = Input::Pipe;
    spec.stdout = Output::Pipe;
    spec.stderr = Output::Pipe;
    let mut launched = launch(&spec).ok()?;
    let (out, err) = (launched.stdout.take(), launched.stderr.take());
    let (mut out, mut err) = (out?, err?);
    let warm = tokio::time::timeout(WARM_LIMIT, async {
        tokio::join!(until_ready(&mut out), until_ready(&mut err))
    })
    .await;
    if !matches!(warm, Ok((true, true))) {
        retire(launched, permit);
        return None;
    }
    launched.stdout = Some(out);
    launched.stderr = Some(err);
    Some((launched, key, permit))
}

impl SpareSlot {
    pub(super) fn new(idle: Duration) -> Self {
        Self {
            state: Arc::default(),
            idle,
            gap: Duration::ZERO,
        }
    }

    /// Waits this long between setting a spare aside and sending to it (for tests that change things in between).
    pub(super) fn with_gap(mut self, gap: Duration) -> Self {
        self.gap = gap;
        self
    }

    /// The process id of the spare that is waiting, if one is.
    pub(super) fn waiting(&self) -> Option<u32> {
        lock(&self.state)
            .spare
            .as_ref()
            .and_then(|s| s.launched.pid())
    }

    /// Hands `command` to the waiting spare if it was started under exactly the sandbox `plan` now asks for.
    pub(super) async fn claim(
        &self,
        plan: &Plan,
        start: &Path,
        command: &str,
        standing: &Confinement,
    ) -> Claim {
        if !eligible(command, start) {
            return Claim::Cold;
        }
        let Some(key) = Key::of(plan) else {
            return Claim::Cold;
        };
        let Some(spare) = lock(&self.state).spare.take() else {
            return Claim::Cold;
        };
        let Spare {
            launched,
            key: started,
            permit,
            ..
        } = spare;
        if started != key {
            retire(launched, permit);
            return Claim::Cold;
        }
        let mut spare = Reserved::new(launched, permit, start, command);
        spare.recheck = Some(Recheck {
            key,
            plan: plan.clone(),
            standing: standing.clone(),
            gap: self.gap,
        });
        Claim::Reserved(Box::new(spare))
    }

    /// Starts the next spare in the background, unless there is one (or one is starting). It is put aside only if the
    /// standing mode is still `plan.mode` when it is ready.
    pub(super) fn refill(&self, plan: Plan, standing: Confinement) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        {
            let mut state = lock(&self.state);
            if state.closed || state.filling || state.spare.is_some() {
                return;
            }
            state.filling = true;
        }
        let (state, idle) = (Arc::clone(&self.state), self.idle);
        runtime.spawn(async move {
            let made = start(&plan).await;
            let Some(id) = deposit(&state, made, &plan, &standing) else {
                return;
            };
            tokio::time::sleep(idle).await;
            let old = lock(&state).spare.take_if(|s| s.id == id);
            if let Some(old) = old {
                retire(old.launched, old.permit);
            }
        });
    }
}

/// Puts a new spare aside, unless there already is one, the shell is gone or the standing mode moved on. Gives its number.
fn deposit(
    state: &Mutex<State>,
    made: Option<(Launched, Key, Permit)>,
    plan: &Plan,
    standing: &Confinement,
) -> Option<u64> {
    let mut held = lock(state);
    held.filling = false;
    let (launched, key, permit) = made?;
    if held.closed || held.spare.is_some() || standing.get() != plan.mode {
        drop(held);
        retire(launched, permit);
        return None;
    }
    held.issued += 1;
    let id = held.issued;
    held.spare = Some(Spare {
        launched,
        key,
        id,
        permit,
    });
    Some(id)
}

impl Drop for SpareSlot {
    fn drop(&mut self) {
        let mut state = lock(&self.state);
        state.closed = true;
        if let Some(spare) = state.spare.take() {
            retire(spare.launched, spare.permit);
        }
    }
}

#[cfg(test)]
#[path = "spare_tests.rs"]
mod tests;
