//! Other coding agents (Claude Code, Codex, Gemini CLI and the rest of the Agent Client Protocol registry) as
//! something a thread can talk to.
//!
//! The agent runs as a child process speaking ACP (JSON-RPC 2.0, one message per line over stdio): `initialize`
//! (protocol v2, falling back to v1), `session/new` or a resume once per thread, then `session/prompt` per turn
//! while it streams `session/update` notifications back. [`Acp::run_turn`] turns those into [`AcpEvent`]s.
//!
//! - `registry.rs`: which agents exist and how to start them.
//! - `local.rs`: what of them is already here (installed, or in npx's cache), so a turn downloads nothing.
//! - `install.rs`: installing an agent under `~/.viv/agents` so it starts with no `npx` and no network.
//! - `auth.rs`: telling whether an agent is signed in, and signing it in, before it is used.
//! - `conn.rs`: a running agent, the handshake and the trace of its traffic.
//! - `session.rs`: opening, reopening and signing in to a session; telling the agent what it missed.
//! - `startup.rs`: opening the session and starting the turn, stoppable all the way.
//! - `modes.rs`: putting the agent in the thread's mode (Plan, Ask or Auto) before each prompt.
//! - `turn.rs`: one turn, how it ends, and stopping it.
//! - `permission.rs`: what the agent may do without asking.
//! - `info.rs`: what the agent says about its session; `stderr.rs`: what it said on the way out.

mod accounts;
mod ask;
mod auth;
mod binary;
mod child_env;
mod conn;
mod diffs;
mod gates;
mod history;
mod info;
mod install;
mod limits;
mod lines;
mod local;
mod models;
mod modes;
#[cfg(test)]
mod modes_tests;
mod own_tools;
mod permission;
mod pipes;
mod registry;
mod reply;
#[cfg(test)]
mod rows_tests;
mod session;
mod startup;
mod stderr;
mod turn;

use std::collections::HashMap;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub use accounts::{Account, accounts};
pub use ask::ask;
pub use auth::{
    AuthKind, AuthMethod, AuthState, Depth, check as check_auth, options as sign_in_options,
    remembered as remembered_sign_in, says_sign_in, sign_in, usable,
};
pub use conn::trace_lines;
use conn::{Conn, quiet, spawn, trace};
pub use history::AgentSession;
pub use info::{AgentCommand, AgentModel, SessionInfo, context_usage, current_model_id, models_of};
pub use install::InstallProgress;
pub use limits::{
    Limit, limit_line, limit_name, limits, record_limits, reported_limits, time_left,
};
pub use models::{known_commands, known_models, preferred_model};
pub use own_tools::{CallFn, McpServerSpec, OfferedTool, OwnTools, SERVER_NAME, ToolOutput};
pub use permission::{asked, changes_what_runs};
pub use pipes::{DELEGATED, run_over};
pub use registry::{Harness, find, harnesses, is_usable, known_name, ready_agents};
pub use reply::Reply;
pub use session::Line;
pub use turn::{AcpEvent, Outcome, PermissionRequest, PromptPart, ToolInfo, TurnEnd, TurnRequest};

/// The `provider` a model served by an agent carries.
pub const PROVIDER: &str = "harness";

const SETUP_LIMIT: Duration = Duration::from_mins(5);
/// How long a test prompt may take.
const DEBUG_PROMPT_LIMIT: Duration = Duration::from_secs(90);

/// How long an agent nobody has used is kept running, and how many unused ones are kept at most. Each is a process of a
/// few hundred megabytes; the next message starts it again in the same session.
const KEEP_IDLE: Duration = Duration::from_mins(20);
const MOST_IDLE: usize = 4;
const LOOK_FOR_IDLE_EVERY: Duration = Duration::from_mins(2);

type Conns = Arc<Mutex<HashMap<(String, String), Arc<Conn>>>>;

/// Ends the agents that have gone unused too long, or are more than are kept, the longest unused first.
fn retire(conns: &Conns, keep_for: Duration, most: usize) -> usize {
    let mut conns = conns.lock().unwrap_or_else(PoisonError::into_inner);
    let mut idle: Vec<(Duration, (String, String))> = conns
        .iter()
        .filter_map(|(key, conn)| Some((conn.idle()?, key.clone())))
        .collect();
    idle.sort_by_key(|(unused, _)| std::cmp::Reverse(*unused));
    let over = idle.len().saturating_sub(most);
    let gone: Vec<_> = idle
        .into_iter()
        .enumerate()
        .filter(|(at, (unused, _))| *at < over || *unused >= keep_for)
        .map(|(_, (_, key))| key)
        .collect();
    for key in &gone {
        // Its process ends when the connection is dropped.
        conns.remove(key);
    }
    gone.len()
}

/// The running agents, one per thread and agent, kept between turns so the conversation carries on in the same
/// session.
#[derive(Default)]
pub struct Acp {
    conns: Conns,
    /// Whether the look for unused agents is going on.
    looking: std::sync::atomic::AtomicBool,
    /// Held while a thread's agent is being started, so two askers get one process.
    starting: gates::Gates,
    /// The model one thread alone uses, by thread.
    wishes: Mutex<HashMap<String, String>>,
}

impl std::fmt::Debug for Acp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Acp").finish_non_exhaustive()
    }
}

impl Acp {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs one turn of `thread` on agent `harness_id` in `cwd`, streaming what it does into `events`.
    /// Stopping through `cancel` asks the agent to stop. An `Err` is a turn that never got going (the agent
    /// isn't installed, isn't set up, or wouldn't start); a turn that began and failed is
    /// [`Outcome::Failed`].
    pub async fn run_turn(
        &self,
        thread: &str,
        harness_id: &str,
        cwd: &str,
        request: &TurnRequest<'_>,
        events: &mpsc::UnboundedSender<AcpEvent>,
        cancel: &CancellationToken,
    ) -> Result<TurnEnd, String> {
        let harness = find(harness_id).await?;
        if !harness.available {
            return Err(format!(
                "{} runs through {}, which isn't installed. Install Node.js (for npx) or uv (for uvx) and try again.",
                harness.name,
                harness.launcher_name()
            ));
        }
        if harness.needs_setup() {
            return Err(format!(
                "{} isn't set up yet. Set it up first (Settings, Providers, Coding agents): it downloads the agent once, which can be a large download.",
                harness.name
            ));
        }
        trace(&harness.name, format!("turn: connecting (thread {thread})"));
        let starting = self.connection(thread, &harness, cwd);
        let Some(conn) = startup::unless_stopped(cancel, starting).await else {
            return Ok(startup::stopped_before_starting());
        };
        let conn = conn?;
        let wish = self
            .wishes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(thread)
            .cloned();
        *conn.wish.lock().unwrap_or_else(PoisonError::into_inner) = wish;
        // What the agent is handed at session start: the user's MCP servers, and Vivianne's own tools beside them.
        let mut servers = own_tools::servers_json(
            request.mcp_servers,
            conn.speaks_v2(),
            conn.takes_stdio_mcp(),
            conn.takes_http_mcp(),
        );
        if let Some(own) = &request.own {
            conn.mcp.offer(own.tools.clone());
            servers.extend(conn.own_mcp_server().await);
        }
        let ran = startup::open_and_run(
            &conn, &harness, thread, cwd, &servers, request, events, cancel,
        );
        let ran = ran.await;
        // Unused from now on, not from when a long turn began.
        conn.touch();
        let end = match ran {
            Ok(end) => end,
            Err(why) => {
                if auth::turn_ended(&harness.id, &Outcome::Failed(why.clone())) {
                    self.forget(thread, &harness.id);
                }
                return Err(why);
            }
        };
        let signed_out = auth::turn_ended(&harness.id, &end.outcome);
        models::remember_commands(&conn, &harness.id);
        if signed_out || !conn.is_alive() {
            self.forget(thread, &harness.id);
        }
        Ok(end)
    }

    /// Lets go of a thread's agent, so the next turn starts a fresh one.
    fn forget(&self, thread: &str, harness_id: &str) {
        self.conns
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&(thread.to_owned(), harness_id.to_owned()));
    }

    /// The sessions agent `harness_id` remembers for the project in `cwd`, or for every folder when it is empty.
    pub async fn list_sessions(
        &self,
        harness_id: &str,
        cwd: &str,
    ) -> Result<Vec<AgentSession>, String> {
        let harness = find(harness_id).await?;
        // The agent still has to start somewhere.
        let at = std::env::home_dir().filter(|_| cwd.is_empty());
        let at = at.map_or_else(|| cwd.to_owned(), |home| home.display().to_string());
        let conn = spawn(&harness, &at).await?;
        history::list(&conn, cwd).await
    }

    /// The agent's sessions for `cwd` that `skip` does not already hold, newest first and at most `most`, each with
    /// what was said in it. One process serves them all. A session that will not load is left out.
    pub async fn new_sessions(
        &self,
        harness_id: &str,
        cwd: &str,
        skip: &std::collections::HashSet<String>,
        most: usize,
    ) -> Result<Vec<(AgentSession, Vec<vivianne_core::Message>)>, String> {
        let harness = find(harness_id).await?;
        let conn = spawn(&harness, cwd).await?;
        let mut found = history::list(&conn, cwd).await?;
        found.retain(|s| !skip.contains(&s.id) && history::same_folder(&s.cwd, cwd));
        found.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        found.truncate(most);
        let mut out = Vec::new();
        for session in found {
            match history::load(&conn, &session.id, cwd).await {
                Ok(said) => out.push((session, said)),
                Err(why) => trace(
                    &harness.name,
                    format!("session {} not imported: {why}", session.id),
                ),
            }
        }
        Ok(out)
    }

    /// The agent sessions Vivianne's own threads already go on in.
    #[must_use]
    pub fn tied_sessions(&self) -> std::collections::HashSet<String> {
        session::saved_sessions()
            .into_values()
            .map(|(id, _)| id)
            .collect()
    }

    /// What was said in the agent's session `session_id`.
    pub async fn read_session(
        &self,
        harness_id: &str,
        session_id: &str,
        cwd: &str,
    ) -> Result<Vec<vivianne_core::Message>, String> {
        let harness = find(harness_id).await?;
        let conn = spawn(&harness, cwd).await?;
        history::load(&conn, session_id, cwd).await
    }

    /// Ties `thread` to the agent's session, so its next message goes on in that session.
    pub fn adopt_session(&self, thread: &str, harness_id: &str, session_id: &str, seen: usize) {
        session::save_session(&session::session_key(thread, harness_id), session_id, seen);
    }

    /// Starts a thread's agent ahead of its first message, so that message doesn't wait for the process to
    /// start and answer `initialize`. Nothing is asked of the agent's model. A failure is left for the turn to
    /// meet and explain.
    pub async fn prepare(&self, thread: &str, harness_id: &str, cwd: &str) {
        let Ok(harness) = find(harness_id).await else {
            return;
        };
        if !harness.available || harness.needs_setup() {
            return;
        }
        if let Err(why) = self.connection(thread, &harness, cwd).await {
            trace(
                &harness.name,
                format!("couldn't start ahead of time: {why}"),
            );
        }
    }

    /// Starts the look for agents nobody uses, once; it ends with this value.
    fn look_for_idle(&self) {
        if self.looking.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let conns = Arc::downgrade(&self.conns);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(LOOK_FOR_IDLE_EVERY).await;
                let Some(conns) = conns.upgrade() else { return };
                let ended = retire(&conns, KEEP_IDLE, MOST_IDLE);
                if ended > 0 {
                    trace("harness", format!("ended {ended} unused agent(s)"));
                }
            }
        });
    }

    async fn connection(
        &self,
        thread: &str,
        harness: &Harness,
        cwd: &str,
    ) -> Result<Arc<Conn>, String> {
        let key = (thread.to_owned(), harness.id.clone());
        let _one_at_a_time = self.starting.hold(&key).await;
        let existing = self
            .conns
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .filter(|c| c.is_alive())
            .cloned();
        if let Some(conn) = existing {
            conn.touch();
            return Ok(conn);
        }
        let conn = spawn(harness, cwd).await?;
        self.look_for_idle();
        self.conns
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, conn.clone());
        Ok(conn)
    }

    /// What the agent has said about this thread's session with it (its commands, mode, options and title), if
    /// one is running.
    #[must_use]
    pub fn session_info(&self, thread: &str, harness_id: &str) -> Option<SessionInfo> {
        let conn = self
            .conns
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(thread.to_owned(), harness_id.to_owned()))
            .cloned()?;
        let info = conn
            .info
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        Some(info)
    }

    /// Switches the agent running this thread to `model_id` (through its model option, or `session/set_model`), and
    /// remembers the choice for every later session with this agent. When no session is open yet, only remembers it:
    /// it is applied as the session opens.
    pub async fn set_model(
        &self,
        thread: &str,
        harness_id: &str,
        model_id: &str,
    ) -> Result<(), String> {
        models::set_preferred(harness_id, model_id);
        let conn = self
            .conns
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(thread.to_owned(), harness_id.to_owned()))
            .cloned();
        let Some(conn) = conn.filter(|c| c.is_alive()) else {
            return Ok(());
        };
        let session = conn.session.lock().await.clone();
        match session {
            Some(session) => models::switch(&conn, &session, model_id).await,
            None => Ok(()),
        }
    }

    /// Has `thread` use `model` from its next turn on, leaving the person's saved choice for the agent as it is. A turn
    /// whose agent does not offer that model fails; it does not run on another. `None`: the saved choice again.
    pub fn use_model(&self, thread: &str, model: Option<&str>) {
        let mut wishes = self.wishes.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(model) = model {
            wishes.insert(thread.to_owned(), model.to_owned());
        } else if wishes.remove(thread).is_some() {
            // Its session is still on the other model, so the next turn opens one again.
            self.conns
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .retain(|(of, _), _| of != thread);
        }
    }

    /// Drops every running agent, so the next turn starts a fresh one: the way out of a stuck one. Returns how
    /// many there were.
    pub fn reset(&self) -> usize {
        let mut conns = self.conns.lock().unwrap_or_else(PoisonError::into_inner);
        let count = conns.len();
        conns.clear(); // the processes end when their connections are dropped
        drop(conns);
        trace(
            "harness",
            format!("reset: dropped {count} running agent(s)"),
        );
        count
    }
}

/// Sets an agent up. An npm agent is installed under `~/.viv/agents` (so it starts with no `npx` and no
/// network), telling `progress` what npm is doing; any other agent's launcher is run once with no input, which
/// fetches the package into the launcher's cache. After that, a turn starts at once.
pub async fn install(
    id: &str,
    progress: &(dyn Fn(InstallProgress) + Sync),
) -> Result<String, String> {
    let harness = find(id).await?;
    if !harness.available {
        return Err(format!(
            "{} runs through {}, which isn't installed. Install Node.js (for npx) or uv (for uvx) first.",
            harness.name,
            harness.launcher_name()
        ));
    }
    if let Some(download) = &harness.download {
        return binary::install(&harness, download, progress).await;
    }
    if let Some(package) = harness.package() {
        return install::install_managed(&harness, package, progress).await;
    }
    let program = which::which(&harness.launcher)
        .map_err(|_| format!("{} isn't installed.", harness.launcher))?;
    let mut command = quiet(&program);
    command
        .args(&harness.args)
        .envs(&harness.env)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    trace(
        &harness.name,
        format!(
            "setting up: {} {}",
            program.display(),
            harness.args.join(" ")
        ),
    );
    let child = command
        .spawn()
        .map_err(|e| format!("Couldn't run {}: {e}", program.display()))?;
    let output = tokio::time::timeout(SETUP_LIMIT, child.wait_with_output())
        .await
        .map_err(|_| format!("{} took over 5 minutes to download.", harness.name))?
        .map_err(|e| e.to_string())?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let tail = last_lines(&stderr, 6);
    trace(
        &harness.name,
        format!("setup finished ({}): {tail}", output.status),
    );
    // The agent may exit non-zero on empty input; a failure to *fetch* is what matters.
    if !output.status.success() && fetch_failed(&stderr) {
        return Err(format!("Couldn't download {}:\n{tail}", harness.name));
    }
    registry::mark_ready(&harness.id);
    Ok(format!("{} is set up.", harness.name))
}

fn fetch_failed(stderr: &str) -> bool {
    [
        "E404",
        "ENOTFOUND",
        "ETIMEDOUT",
        "code E",
        "not found in the registry",
    ]
    .iter()
    .any(|sign| stderr.contains(sign))
}

fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.contains("npm warn")).collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

// ── Testing an agent by hand ────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct Step {
    pub name: String,
    pub ok: bool,
    pub millis: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct DebugReport {
    pub steps: Vec<Step>,
    /// What the agent said to the test prompt.
    pub reply: String,
    pub trace: Vec<String>,
}

fn step(name: &str, ok: bool, since: Instant, detail: String) -> Step {
    Step {
        name: name.to_owned(),
        ok,
        millis: u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX),
        detail,
    }
}

/// Starts the agent fresh and walks it through what a turn needs, timing each step and saying what failed:
/// start and `initialize`, open a session, then one short prompt. Nothing here touches a thread.
pub async fn debug(id: &str, prompt: Option<String>) -> Result<DebugReport, String> {
    let harness = find(id).await?;
    let mut report = DebugReport::default();
    let started = Instant::now();
    report.steps.push(step(
        "Launcher found",
        harness.available,
        started,
        if harness.available {
            format!("{} {}", harness.launcher, harness.args.join(" "))
        } else {
            format!("{} isn't installed", harness.launcher_name())
        },
    ));
    if harness.available && harness.package().is_some() {
        let installed = !harness.needs_setup();
        let detail = if harness.managed {
            "installed under ~/.viv/agents"
        } else if harness.ready {
            "already in npx's cache"
        } else {
            "not installed: use Set up first (it downloads the agent once)"
        };
        report
            .steps
            .push(step("Installed", installed, started, detail.to_owned()));
        if !installed {
            report.trace = trace_lines();
            return Ok(report);
        }
    }
    if harness.available {
        walk(&harness, prompt, &mut report).await;
    }
    report.trace = trace_lines();
    Ok(report)
}

#[allow(clippy::semicolon_if_nothing_returned)]
async fn walk(harness: &Harness, prompt: Option<String>, report: &mut DebugReport) {
    let cwd = std::env::current_dir().map_or_else(|_| ".".to_owned(), |d| d.display().to_string());
    trace(&harness.name, "debug: starting");

    let t = Instant::now();
    let conn = match spawn(harness, &cwd).await {
        Ok(conn) => {
            report.steps.push(step(
                "Start and initialize",
                true,
                t,
                format!("protocol version {}", conn.version()),
            ));
            conn
        }
        Err(why) => {
            report
                .steps
                .push(step("Start and initialize", false, t, why));
            return;
        }
    };

    let t = Instant::now();
    let thread = format!("{}debug-{}", session::DELEGATE, harness.id);
    let session = match session::open_with(&conn, harness, None, &cwd, &[]).await {
        Ok(session) => {
            report.steps.push(step(
                "Open a session",
                true,
                t,
                format!("session {session}"),
            ));
            session
        }
        Err(why) => {
            report.steps.push(step("Open a session", false, t, why));
            return;
        }
    };

    // One short prompt through the real turn loop, with a time limit. A permission asked here is a failure to
    // report, not a thing to grant.
    let t = Instant::now();
    let (tx, mut events) = mpsc::unbounded_channel();
    let cancel = CancellationToken::new();
    let limit = cancel.clone();
    let timer = tokio::spawn(async move {
        tokio::time::sleep(DEBUG_PROMPT_LIMIT).await;
        limit.cancel();
    });
    let reader = tokio::spawn(async move {
        let mut reply = String::new();
        while let Some(event) = events.recv().await {
            match event {
                AcpEvent::Text(piece) => reply.push_str(&piece),
                AcpEvent::Permission(request) => {
                    trace(
                        "debug",
                        format!(
                            "it asked permission: {}",
                            request.why.clone().unwrap_or_default()
                        ),
                    );
                    request.answer(false);
                }
                _ => {}
            }
        }
        reply
    });
    let text = prompt.unwrap_or_else(|| "Reply with the single word: ok".to_owned());
    let parts = [PromptPart::Text(text)];
    let request = TurnRequest {
        prompt: &parts,
        earlier: &[],
        plan_mode: false,
        bypass: false,
        mcp_servers: &[],
        own: None,
    };
    let end = turn::run(&conn, harness, &session, &thread, &request, &tx, &cancel).await;
    timer.abort();
    drop(tx);
    report.reply = reader.await.unwrap_or_default();
    match end.outcome {
        Outcome::Finished => {
            report
                .steps
                .push(step("Answer a prompt", true, t, "it answered".to_owned()))
        }
        Outcome::Stopped => report.steps.push(step(
            "Answer a prompt",
            false,
            t,
            "no answer in 90s".to_owned(),
        )),
        Outcome::Failed(why) => report.steps.push(step("Answer a prompt", false, t, why)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_unused_agent_is_ended_and_one_that_works_is_not() {
        let conns = Conns::default();
        let add = |name: &str| {
            let (conn, peer) = conn::testing::peer(name);
            conns
                .lock()
                .unwrap()
                .insert((name.to_owned(), "a".to_owned()), conn.clone());
            (conn, peer)
        };
        let (old, _p1) = add("old");
        *old.used.lock().unwrap() = std::time::Instant::now()
            .checked_sub(Duration::from_secs(60))
            .unwrap();
        let (busy, _p2) = add("busy");
        *busy.used.lock().unwrap() = *old.used.lock().unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        *busy.sink.lock().unwrap() = Some(tx);
        let (_new, _p3) = add("new");
        assert_eq!(retire(&conns, Duration::from_secs(3600), 5), 0);
        assert_eq!(retire(&conns, Duration::from_secs(30), 5), 1);
        assert!(
            !conns
                .lock()
                .unwrap()
                .contains_key(&("old".to_owned(), "a".to_owned()))
        );
        assert_eq!(
            retire(&conns, Duration::from_secs(3600), 0),
            1,
            "more than are kept"
        );
        assert_eq!(conns.lock().unwrap().len(), 1, "the one that works stays");
    }

    #[test]
    fn setup_output_is_cut_to_its_last_lines_without_npm_warnings() {
        let text = "npm warn deprecated x\nline 1\nline 2\nline 3";
        assert_eq!(last_lines(text, 2), "line 2\nline 3");
        assert_eq!(last_lines("", 3), "");
    }

    #[test]
    fn only_a_download_failure_counts_as_a_failed_setup() {
        assert!(fetch_failed("npm ERR! code E404"));
        assert!(!fetch_failed("agent: nothing to read"));
    }

    #[test]
    fn resetting_with_nothing_running_drops_nothing() {
        assert_eq!(Acp::new().reset(), 0);
        assert!(Acp::new().session_info("t", "a").is_none());
    }

    #[test]
    fn the_providers_own_name_is_harness() {
        assert_eq!(PROVIDER, "harness");
    }
}
