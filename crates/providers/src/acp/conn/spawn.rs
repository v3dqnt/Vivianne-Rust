//! Part of `conn.rs`.

use super::{
    Arc, AsyncBufRead, AsyncBufReadExt, AsyncWrite, AtomicBool, AtomicU64, AtomicUsize, Bridge,
    BufReader, Conn, Harness, HashMap, INITIALIZE_FETCHING, INITIALIZE_INSTALLED, Incoming, Mutex,
    NpxCache, OLDEST_PROTOCOL_VERSION, OnceLock, Ordering, PROTOCOL_VERSION, PathBuf, Pending,
    PoisonError, RpcError, STOP_KILL_AFTER, SessionInfo, Sink, Stdio, TreeKillOnDrop,
    UNSUPPORTED_VERSION, Value, Weak, accounts, cancelled_outcome, info, json, mark_ready, quiet,
    trace, watch,
};

// ── Starting one ────────────────────────────────────────────────────────────

/// The environment the agent starts with: its registry entry's, plus the switch the Claude adapter reads to
/// allow ACP v2. A value the user set wins.
pub(super) fn launch_env(harness: &Harness) -> HashMap<String, String> {
    let mut env = harness.env.clone();
    if harness.id == "claude-acp" {
        env.entry("CLAUDE_AGENT_ACP_EXPERIMENTAL_V2".to_owned())
            .or_insert_with(|| "1".to_owned());
    }
    env
}

/// What to run for this agent: an npx agent already in npx's cache starts straight from it with `node`;
/// anything else through its launcher, found on the PATH (`npx.cmd` on Windows).
pub(super) fn command_for(harness: &Harness) -> Result<(PathBuf, Vec<String>), String> {
    let cached = if harness.launcher == "npx" {
        harness.package().and_then(|p| NpxCache::here().script(p))
    } else {
        None
    };
    if let Some(script) = cached {
        let node = which::which("node").map_err(|_| {
            format!(
                "{} needs Node.js, which isn't on this computer's PATH.",
                harness.name
            )
        })?;
        // Whatever follows `-y <package>` is the agent's own arguments.
        let package = harness.package().unwrap_or_default();
        let rest = harness
            .args
            .iter()
            .skip_while(|a| a.as_str() != package)
            .skip(1)
            .cloned();
        return Ok((
            node,
            std::iter::once(script.to_string_lossy().into_owned())
                .chain(rest)
                .collect(),
        ));
    }
    let program = which::which(&harness.launcher).map_err(|_| {
        format!(
            "{} runs through {}, which isn't installed.",
            harness.name, harness.launcher
        )
    })?;
    Ok((program, harness.args.clone()))
}

/// Starts the agent, reads what it writes, and runs `initialize`.
pub(crate) async fn spawn(harness: &Harness, cwd: &str) -> Result<Arc<Conn>, String> {
    let (program, args) = command_for(harness)?;
    let mut command = quiet(&program);
    command
        .args(&args)
        .envs(launch_env(harness))
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
    trace(
        &harness.name,
        format!(
            "starting: {} {} (in {cwd})",
            program.display(),
            args.join(" ")
        ),
    );
    let mut child = command.spawn().map_err(|e| {
        format!(
            "Couldn't start {} ({}): {e}",
            harness.name,
            program.display()
        )
    })?;
    let pid = child.id();
    let stdin = child.stdin.take().ok_or("the agent has no input")?;
    let stdout = child.stdout.take().ok_or("the agent has no output")?;
    let stderr = child.stderr.take().ok_or("the agent has no error output")?;

    let conn = wire(
        Box::new(stdin),
        Box::new(BufReader::new(stdout)),
        Some(child),
        TreeKillOnDrop { pid },
        harness.name.clone(),
    );

    // Its stderr is its log; the last lines also explain a failure, so they are kept on the connection. The
    // reader holds it weakly: it must not keep a connection alive past the turn that ends it.
    let (name, weak) = (harness.name.clone(), Arc::downgrade(&conn));
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            trace(&name, format!("stderr: {line}"));
            if let Some(conn) = weak.upgrade() {
                conn.remember_stderr(&line);
            }
        }
        if let Some(conn) = weak.upgrade() {
            let _ = conn.stderr_done.send_replace(true);
        }
    });

    let _ = conn.agent.set(harness.id.clone());
    handshake(&conn, harness).await?;
    mark_ready(&harness.id);
    Ok(conn)
}

/// A connection over a pair of pipes: an agent's stdio when it runs as a child process, an in-process peer in
/// tests. The reader starts at once, so answers and notifications arrive while the caller is still sending.
pub(crate) fn wire(
    stdin: Box<dyn AsyncWrite + Unpin + Send>,
    stdout: Box<dyn AsyncBufRead + Unpin + Send>,
    child: Option<tokio::process::Child>,
    tree: TreeKillOnDrop,
    who: String,
) -> Arc<Conn> {
    let pending: Pending = Arc::default();
    let sink: Sink = Arc::default();
    let alive = Arc::new(AtomicBool::new(true));
    let conn = Arc::new(Conn {
        stdin: tokio::sync::Mutex::new(stdin),
        pending: pending.clone(),
        next: AtomicU64::new(1),
        sink: sink.clone(),
        alive: alive.clone(),
        session: tokio::sync::Mutex::new(None),
        version: AtomicU64::new(0),
        caps: OnceLock::new(),
        seen: AtomicUsize::new(0),
        cost: Mutex::new(0.0),
        modes_before: Mutex::default(),
        info: Mutex::new(SessionInfo::default()),
        agent: OnceLock::new(),
        auth_state: Mutex::new(None),
        _child: tokio::sync::Mutex::new(child),
        tree,
        stderr: Mutex::new(String::new()),
        stderr_done: watch::channel(false).0,
        stop_kill_after: AtomicU64::new(
            u64::try_from(STOP_KILL_AFTER.as_millis()).unwrap_or(u64::MAX),
        ),
        mcp: Bridge::new(),
        mcp_http: tokio::sync::Mutex::new(None),
        told: Mutex::new(None),
    });
    tokio::spawn(read_loop(
        stdout,
        Arc::downgrade(&conn),
        pending,
        sink,
        alive,
        who,
    ));
    conn
}

/// Everything the agent writes on stdout: answers to our requests, its own requests, and `session/update`
/// notifications.
#[allow(clippy::semicolon_if_nothing_returned)]
pub(super) async fn read_loop(
    reader: Box<dyn AsyncBufRead + Unpin + Send>,
    conn: Weak<Conn>,
    pending: Pending,
    sink: Sink,
    alive: Arc<AtomicBool>,
    who: String,
) {
    let mut lines = reader.lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            trace(&who, format!("stdout (not JSON): {line}"));
            continue;
        };
        // Streamed text would drown everything else; the rest is shown.
        let is_chunk = msg
            .pointer("/params/update/sessionUpdate")
            .and_then(Value::as_str)
            .is_some_and(|k| k.ends_with("_chunk"));
        if !is_chunk {
            trace(&who, format!("<- {line}"));
        }
        let method = msg.get("method").and_then(Value::as_str);
        let id = msg.get("id").cloned();
        match (method, id) {
            // An answer to one of ours.
            (None, Some(id)) => answer(&pending, &id, &msg),
            // It asks us something.
            (Some(method), Some(id)) => {
                ask(
                    &conn,
                    &sink,
                    method,
                    id,
                    msg.get("params").cloned().unwrap_or(Value::Null),
                )
                .await
            }
            // A notification: the account the agent is signed in with.
            (Some("_auth/status_update"), None) => {
                if let Some(id) = conn.upgrade().and_then(|c| c.agent.get().cloned()) {
                    accounts::note(&id, &msg["params"]);
                }
            }
            // A notification: whether the agent is signed in.
            (Some("auth/status_update"), None) => {
                let state = msg
                    .pointer("/params/state")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                if let (Some(conn), Some(state)) = (conn.upgrade(), state) {
                    *conn
                        .auth_state
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner) = Some(state);
                }
            }
            // A notification: the session's progress.
            (Some("session/update"), None) => {
                // An agent lists its commands as soon as a session opens, before any turn is listening.
                if let (Some(conn), Some(update)) = (conn.upgrade(), msg.pointer("/params/update"))
                    && let Some(kind) = update.get("sessionUpdate").and_then(Value::as_str)
                    && info::is_session_info(kind)
                {
                    info::apply_session_info(
                        &mut conn.info.lock().unwrap_or_else(PoisonError::into_inner),
                        kind,
                        update,
                    );
                }
                if let Some(sink) = sink.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
                    let _ = sink.send(Incoming::Update(
                        msg.get("params").cloned().unwrap_or(Value::Null),
                    ));
                }
            }
            _ => {}
        }
    }
    alive.store(false, Ordering::SeqCst);
    trace(&who, "the agent's output closed: it exited");
    // Whatever was waiting will never be answered now.
    for (_, waiting) in pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .drain()
    {
        let _ = waiting.send(Err(RpcError::transport("the agent exited")));
    }
}

pub(super) fn answer(pending: &Pending, id: &Value, msg: &Value) {
    let waiting = id.as_u64().and_then(|n| {
        pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&n)
    });
    let Some(waiting) = waiting else { return };
    let outcome = match msg.get("error") {
        Some(e) => Err(RpcError {
            code: e.get("code").and_then(Value::as_i64).unwrap_or(0),
            message: e
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("error")
                .to_owned(),
            data: e.get("data").cloned().unwrap_or(Value::Null),
        }),
        None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
    };
    let _ = waiting.send(outcome);
}

/// A request from the agent. A permission or a form goes to whoever is running the prompt; nothing else is
/// offered (no file access, no terminal), and a permission or a form asked outside a prompt is answered as
/// cancelled.
pub(super) async fn ask(conn: &Weak<Conn>, sink: &Sink, method: &str, id: Value, params: Value) {
    // The agent's own requests to Vivianne's tools: answered on their own, a call may take a while.
    if method.starts_with("mcp/") {
        let Some(conn) = conn.upgrade() else { return };
        let method = method.to_owned();
        tokio::spawn(async move { conn.answer_mcp(id, method, params).await });
        return;
    }
    if matches!(method, "session/request_permission" | "elicitation/create") {
        let item = if method == "elicitation/create" {
            Incoming::Elicitation { id: id.clone() }
        } else {
            Incoming::Permission {
                id: id.clone(),
                params,
            }
        };
        let sent = sink
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|s| s.send(item).is_ok());
        if sent == Some(true) {
            return;
        }
    }
    let Some(conn) = conn.upgrade() else { return };
    let _ = match method {
        "session/request_permission" => conn.reply(id, cancelled_outcome()).await,
        "elicitation/create" => conn.reply(id, json!({ "action": "cancel" })).await,
        other => conn.refuse(id, other).await,
    };
}

// ── The first exchange ──────────────────────────────────────────────────────

/// What `initialize` sends: the newest version Vivianne speaks, and who we are. Vivianne offers no client
/// capabilities: the agent does its own file and shell work.
pub(super) fn initialize_params() -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "capabilities": {},
        "info": { "name": "vivianne", "title": "Vivianne", "version": env!("CARGO_PKG_VERSION") },
    })
}

/// What an agent's refusal to `initialize` means. A version mismatch names the versions it does speak, which
/// is more use than its code.
pub(super) fn explain_initialize_failure(harness: &Harness, error: &RpcError) -> String {
    let supported: Vec<String> = error
        .data
        .get("supported")
        .and_then(Value::as_array)
        .map(|v| {
            v.iter()
                .filter_map(Value::as_u64)
                .map(|n| n.to_string())
                .collect()
        })
        .unwrap_or_default();
    if error.code == UNSUPPORTED_VERSION && !supported.is_empty() {
        return format!(
            "{} only speaks version {} of the agent protocol, which this version of Vivianne doesn't. Update Vivianne or the agent.",
            harness.name,
            supported.join(", ")
        );
    }
    format!("{} didn't start: {error}", harness.name)
}

/// Agrees the protocol version and learns what the agent can do. The answer is kept on the connection as
/// `caps`, the version as `version`.
pub(crate) async fn handshake(conn: &Conn, harness: &Harness) -> Result<Value, String> {
    let limit = if harness.managed {
        INITIALIZE_INSTALLED
    } else {
        INITIALIZE_FETCHING
    };
    let hello = conn
        .request("initialize", initialize_params(), Some(limit))
        .await
        .map_err(|e| explain_initialize_failure(harness, &e))?;
    let version = hello
        .get("protocolVersion")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{} answered `initialize` without a protocol version. Update it, or update Vivianne.", harness.name))?;
    if !(OLDEST_PROTOCOL_VERSION..=PROTOCOL_VERSION).contains(&version) {
        return Err(format!(
            "{} speaks version {version} of the agent protocol; Vivianne speaks {OLDEST_PROTOCOL_VERSION} to {PROTOCOL_VERSION}. Update Vivianne or the agent.",
            harness.name
        ));
    }
    conn.version.store(version, Ordering::SeqCst);
    let _ = conn.caps.set(hello.clone());
    trace(
        &harness.name,
        format!("initialized: protocol version {version}"),
    );
    Ok(hello)
}
