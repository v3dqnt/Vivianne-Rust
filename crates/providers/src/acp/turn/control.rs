//! Part of `turn.rs`.

use super::{
    AcpEvent, Arc, CancellationToken, Conn, DELEGATE, Disposition, Harness, Ordering,
    PermissionRequest, PromptPart, RpcError, STOP_CLOSE_TIMEOUT, ToolInfo, TurnRequest,
    UnboundedSender, Value, cancelled_outcome, digest, disposition, forget_session, json, oneshot,
    permission_ask, permission_outcome, prompt_json, session_key, trace,
};

// ── Stopping ────────────────────────────────────────────────────────────────

/// Stops a turn for good. `session/cancel` is a notification sent from its own task, so an agent that has
/// stopped reading cannot hold Stop up. A session-wide Stop also closes the session, which is what ends the
/// work a cancel alone leaves running: every v2 agent has `session/close`, a v1 agent only when it says so.
/// Returns whether the session was closed, so the turn is not saved for a session that no longer exists.
pub(super) async fn stop_turn(
    conn: &Arc<Conn>,
    session: &str,
    thread: &str,
    harness_id: &str,
) -> bool {
    let cancel = conn.clone();
    let id = session.to_owned();
    tokio::spawn(async move {
        let _ = cancel
            .notify("session/cancel", json!({ "sessionId": id }))
            .await;
    });
    if !conn.cap(
        "/capabilities/session",
        "/agentCapabilities/sessionCapabilities/close",
    ) {
        return false;
    }
    // The session is gone from here on: a turn that starts before the close is answered must open a new one
    // rather than reuse it.
    *conn.session.lock().await = None;
    let close = conn.clone();
    let (id, key, saved) = (
        session.to_owned(),
        session_key(thread, harness_id),
        !thread.starts_with(DELEGATE),
    );
    tokio::spawn(async move {
        // A close refused because the session is already gone is a close; one that hangs is abandoned, and the
        // kill fallback covers it.
        let _ = close
            .request(
                "session/close",
                json!({ "sessionId": id }),
                Some(STOP_CLOSE_TIMEOUT),
            )
            .await;
        if saved {
            forget_session(&key, &id);
        }
    });
    true
}

// ── What the agent asks ─────────────────────────────────────────────────────

/// Answers one permission request: allows it, refuses it, or asks the user, and gives up on the user when Stop
/// is pressed. Runs on its own task so the turn's other updates keep flowing while a dialog is open.
#[allow(clippy::too_many_arguments)]
pub(super) async fn answer_permission(
    conn: Arc<Conn>,
    who: String,
    events: UnboundedSender<AcpEvent>,
    cancel: CancellationToken,
    id: Value,
    params: Value,
    known_kind: Option<String>,
    (plan_mode, bypass): (bool, bool),
) {
    let ask = permission_ask(&params, known_kind);
    let outcome = match disposition(ask.kind.as_deref().unwrap_or("other"), plan_mode, bypass) {
        Disposition::Allow => permission_outcome(&ask.options, true),
        Disposition::Deny => {
            trace(
                &who,
                format!(
                    "refused in plan mode: {}",
                    ask.title.as_deref().unwrap_or("?")
                ),
            );
            permission_outcome(&ask.options, false)
        }
        Disposition::Ask => {
            let (reply, answer) = oneshot::channel();
            let why = ask.title.as_deref().map(|t| format!("{who} wants to: {t}"));
            let request = PermissionRequest {
                tool: ToolInfo {
                    id: ask.id.clone(),
                    name: ask.name.clone(),
                    args: ask.args.clone(),
                },
                why,
                reply,
            };
            if events.send(AcpEvent::Permission(request)).is_err() {
                permission_outcome(&ask.options, false)
            } else {
                tokio::select! {
                    // Stopped: the protocol asks a client that cancels to answer every open request this way.
                    () = cancel.cancelled() => cancelled_outcome(),
                    decided = answer => permission_outcome(&ask.options, decided.unwrap_or(false)),
                }
            }
        }
    };
    let _ = conn.reply(id, outcome).await;
}

// ── The turn ────────────────────────────────────────────────────────────────

/// What the agent hasn't been told about the thread, then the user's message.
pub(super) fn build_prompt(
    conn: &Conn,
    harness: &Harness,
    request: &TurnRequest<'_>,
) -> Vec<Value> {
    let mut prompt = Vec::new();
    // A message that starts with `/` is a command of the agent's own: nothing goes before it, or it would no
    // longer start the prompt.
    let slash = request.prompt.iter().find_map(|p| {
        if let PromptPart::Text(text) = p {
            Some(text.trim_start().starts_with('/'))
        } else {
            None
        }
    }) == Some(true);
    if !slash {
        let seen = conn.seen.load(Ordering::SeqCst);
        let missed = request.earlier.get(seen..).unwrap_or(request.earlier);
        if let Some(digest) = digest(missed) {
            prompt.push(json!({ "type": "text", "text": digest }));
        }
        // Where it is running and what it has: said once, and again only when that changes. Only to a turn that
        // is for the user (one that carries Vivianne's tools), not to an internal check such as a sign-in probe.
        let tools: &[super::super::own_tools::OfferedTool] =
            request.own.as_ref().map_or(&[], |own| &own.tools);
        let told_now = if request.own.is_none() {
            None
        } else {
            let mut last = conn
                .told
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let (send, now) =
                super::super::own_tools::next_instructions(&last, request.plan_mode, tools);
            *last = now;
            send
        };
        if let Some(text) = told_now {
            prompt.push(json!({ "type": "text", "text": text }));
        }
    }
    prompt.extend(prompt_json(
        request.prompt,
        conn.takes_images(),
        &harness.name,
    ));
    prompt
}

/// Ends the turn's access to Vivianne's tools when it is dropped, however the turn ends.
pub(super) struct EndOwnTools(pub(super) Arc<Conn>);

impl Drop for EndOwnTools {
    fn drop(&mut self) {
        self.0.mcp.end();
    }
}

/// Stops the running prompt when this is dropped, so a cancelled turn doesn't keep the agent working.
pub(super) struct PromptGuard(pub(super) tokio::task::JoinHandle<Result<Value, RpcError>>);

impl Drop for PromptGuard {
    fn drop(&mut self) {
        self.0.abort();
    }
}
