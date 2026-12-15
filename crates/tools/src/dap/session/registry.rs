//! Part of `session.rs`.

use super::*;

pub(super) async fn pump(session: Weak<Session>, via: Arc<DapClient>, mut events: mpsc::UnboundedReceiver<AdapterEvent>) {
    while let Some(event) = events.recv().await {
        let Some(session) = session.upgrade() else { break };
        match event {
            // A second session is started on its own task: it handshakes, and the adapter waits for the answer meanwhile.
            AdapterEvent::StartDebugging { seq, arguments } => {
                let via = via.clone();
                tokio::spawn(async move {
                    let outcome = session.allow_and_open_child(&arguments).await;
                    via.reply_reverse(seq, "startDebugging", outcome.map(|_| json!({}))).await;
                });
            }
            AdapterEvent::RunInTerminal { seq, arguments } => {
                let via = via.clone();
                tokio::spawn(async move {
                    let outcome = session.run_in_terminal(&arguments).await;
                    via.reply_reverse(seq, "runInTerminal", outcome).await;
                });
            }
            other => session.apply(other),
        }
    }
}

/// Events of a child session: the program's output and stops count for the whole session, but its own end does not end the session.
pub(super) async fn child_pump(session: Weak<Session>, child: Arc<DapClient>, mut events: mpsc::UnboundedReceiver<AdapterEvent>, initialized: Arc<tokio::sync::Notify>) {
    while let Some(event) = events.recv().await {
        let Some(sess) = session.upgrade() else { break };
        match event {
            AdapterEvent::Event { name, .. } if name == "initialized" => initialized.notify_one(),
            AdapterEvent::Event { name, .. } if name == "terminated" || name == "exited" => sess.drop_child(&child),
            AdapterEvent::Closed(_) => {
                sess.drop_child(&child);
                break;
            }
            AdapterEvent::StartDebugging { seq, arguments } => {
                let (via, sess2) = (child.clone(), sess.clone());
                tokio::spawn(async move {
                    let outcome = sess2.allow_and_open_child(&arguments).await;
                    via.reply_reverse(seq, "startDebugging", outcome.map(|_| json!({}))).await;
                });
            }
            AdapterEvent::RunInTerminal { seq, arguments } => {
                let (via, sess2) = (child.clone(), sess.clone());
                tokio::spawn(async move {
                    let outcome = sess2.run_in_terminal(&arguments).await;
                    via.reply_reverse(seq, "runInTerminal", outcome).await;
                });
            }
            event => {
                // Whoever stops is who the agent is looking at.
                if matches!(&event, AdapterEvent::Event { name, .. } if name == "stopped") {
                    *sess.focus.lock().unwrap_or_else(|e| e.into_inner()) = child.clone();
                }
                sess.apply(event);
            }
        }
    }
}

// ── The sessions, per thread ─────────────────────────────────────────────────

lazy_static::lazy_static! {
    static ref SESSIONS: StdMutex<HashMap<String, Arc<Session>>> = StdMutex::new(HashMap::new());
}

pub(super) static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// The session of this thread, if it has one.
pub fn get(thread: &str) -> Option<Arc<Session>> {
    SESSIONS.lock().unwrap_or_else(|e| e.into_inner()).get(thread).cloned()
}

pub fn all() -> Vec<(String, Arc<Session>)> {
    SESSIONS.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

pub(super) fn register(thread: &str, session: Arc<Session>) {
    SESSIONS.lock().unwrap_or_else(|e| e.into_inner()).insert(thread.to_string(), session);
}

/// What a launch or attach asks for beyond the program.
#[derive(Default)]
pub struct Target {
    pub adapter: Option<String>,
    pub breakpoints: Vec<(String, u32, Option<String>)>,
    pub approver: Option<Approver>,
}

pub(super) fn replace_old(thread: &str) -> Result<Option<Arc<Session>>, String> {
    match get(thread) {
        Some(old) if old.is_live() => Err(format!("the debug session {} is still running {}: terminate it before starting another", old.id, old.program)),
        other => Ok(other),
    }
}

pub(super) async fn connect(resolved: &super::super::config::Resolved, cwd: &str) -> Result<(Arc<DapClient>, mpsc::UnboundedReceiver<AdapterEvent>), String> {
    if resolved.adapter.listen {
        DapClient::spawn_listening(&resolved.command, &resolved.args, cwd, &resolved.adapter.env).await
    } else {
        DapClient::spawn(&resolved.command, &resolved.args, cwd, &resolved.adapter.env).await
    }
}

/// Start debugging `program` for `thread`. A thread has one session at a time: a finished one is replaced, a live one must be ended first.
pub async fn launch(thread: &str, program: &str, cwd: &str, args: &[String], target: Target) -> Result<Arc<Session>, String> {
    if let Some(old) = replace_old(thread)? {
        old.terminate().await;
    }
    let resolved = super::super::config::select(program, target.adapter.as_deref(), cwd)?;
    let (client, events) = connect(&resolved, cwd).await?;
    let id = format!("debug-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
    let is_dir = std::path::Path::new(program).is_dir();
    let spec = StartSpec {
        id,
        adapter: resolved.adapter.name.clone(),
        children: resolved.adapter.children,
        program: program.to_string(),
        cwd: cwd.to_string(),
        request: "launch",
        request_arguments: super::super::config::launch_arguments(&resolved.adapter, program, cwd, args, is_dir),
        breakpoints: target.breakpoints,
        approver: target.approver,
    };
    let session = Session::start(spec, client, events).await?;
    register(thread, session.clone());
    Ok(session)
}

/// Attach to a running process (`pid`) or to a program listening for a debugger (`port`, on `host`).
pub async fn attach(thread: &str, pid: Option<i64>, port: Option<u16>, host: &str, cwd: &str, target: Target) -> Result<Arc<Session>, String> {
    if pid.is_none() && port.is_none() {
        return Err("give a 'pid' or a 'port' to attach to".into());
    }
    if let Some(old) = replace_old(thread)? {
        old.terminate().await;
    }
    let resolved = super::super::config::select_attach(target.adapter.as_deref(), port, cwd)?;
    let (client, events) = connect(&resolved, cwd).await?;
    let id = format!("debug-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
    let what = match (pid, port) {
        (Some(p), _) => format!("process {p}"),
        (None, Some(p)) => format!("{host}:{p}"),
        _ => String::new(),
    };
    let spec = StartSpec {
        id,
        adapter: resolved.adapter.name.clone(),
        children: resolved.adapter.children,
        program: what,
        cwd: cwd.to_string(),
        request: "attach",
        request_arguments: super::super::config::attach_arguments(&resolved.adapter, pid, port, host, cwd),
        breakpoints: target.breakpoints,
        approver: target.approver,
    };
    let session = Session::start(spec, client, events).await?;
    register(thread, session.clone());
    Ok(session)
}

/// End this thread's session, if it has one.
pub async fn end(thread: &str) -> bool {
    let session = SESSIONS.lock().unwrap_or_else(|e| e.into_inner()).remove(thread);
    match session {
        Some(s) => {
            s.terminate().await;
            true
        }
        None => false,
    }
}

/// End every session (the app is closing): no adapter or program is left running.
pub async fn shutdown_all() {
    let sessions: Vec<Arc<Session>> = SESSIONS.lock().unwrap_or_else(|e| e.into_inner()).drain().map(|(_, s)| s).collect();
    for s in sessions {
        s.terminate().await;
    }
}
