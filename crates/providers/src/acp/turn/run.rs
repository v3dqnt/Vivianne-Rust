//! Part of `turn.rs`.

use super::{
    AcpEvent, Arc, AtomicUsize, CancellationToken, Conn, DELEGATE, Duration, EndOwnTools, Harness,
    Incoming, Instant, Ordering, Outcome, PromptGuard, RpcError, SETTLE_CHECK, Spent, TurnEnd,
    TurnRequest, UnboundedSender, Updates, Value, another_sessions_state, answer_permission,
    build_prompt, call_id, forget_session, json, kill_tree, looks_unauthenticated, mpsc,
    needs_sign_in, options_of, permission_outcome, save_session, session_key, stderr, stop_turn,
    trace, turn_settled, turn_usage,
};

/// Runs the turn on an open session, sending what the agent does into `events`.
#[allow(clippy::too_many_lines)]
pub(crate) async fn run(
    conn: &Arc<Conn>,
    harness: &Harness,
    session: &str,
    thread: &str,
    request: &TurnRequest<'_>,
    events: &UnboundedSender<AcpEvent>,
    cancel: &CancellationToken,
) -> TurnEnd {
    // Before anything is said to it: an agent in the wrong mode would act without asking.
    let want = super::super::modes::Want::of(request.plan_mode, request.bypass);
    let held = super::super::modes::hold(conn, harness, session, want);
    match super::super::startup::unless_stopped(cancel, held).await {
        Some(Ok(())) => {}
        Some(Err(why)) => {
            return TurnEnd {
                outcome: Outcome::Failed(why),
                reply: String::new(),
            };
        }
        None => return super::super::startup::stopped_before_starting(),
    }
    let prompt = build_prompt(conn, harness, request);
    // Vivianne's own tools answer calls for this turn, and only this one.
    let _own = request.own.as_ref().map(|own| {
        conn.mcp.begin(own.call.clone());
        EndOwnTools(conn.clone())
    });
    let (tx, mut incoming) = mpsc::unbounded_channel();
    *conn
        .sink
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(tx);
    let (prompt_conn, session_id) = (conn.clone(), session.to_owned());
    let mut done = PromptGuard(tokio::spawn(async move {
        prompt_conn
            .request(
                "session/prompt",
                json!({ "sessionId": session_id, "prompt": prompt }),
                None,
            )
            .await
    }));

    let follows_work = conn.speaks_v2();
    let mut updates = Updates::new(&harness.name, thread, follows_work);
    updates.harness.clone_from(&harness.id);
    let mut reply = super::super::reply::Reply::default();
    let mut response = Value::Null;
    // A v2 turn ends on the session going idle, not on the answer to `session/prompt`.
    let mut accepted = !follows_work;
    let mut answered = false;
    // Dialogs waiting on the user: a turn does not end under one.
    let waiting = Arc::new(AtomicUsize::new(0));
    let mut stopped_at: Option<Instant> = None;
    let mut closed = false;
    let mut settle = tokio::time::interval(SETTLE_CHECK);

    let answer = loop {
        let kill_at = stopped_at
            .map(|at| at + Duration::from_millis(conn.stop_kill_after.load(Ordering::SeqCst)));
        tokio::select! {
            result = &mut done.0, if !answered => {
                answered = true;
                match result.unwrap_or_else(|e| Err(RpcError::transport(e.to_string()))) {
                    Ok(value) => {
                        accepted = true;
                        response = value;
                        // v1: the answer is the end of the turn. v2: unless the session already went idle, its
                        // work is still running.
                        if !follows_work || turn_settled(updates.work.as_deref(), true, waiting.load(Ordering::SeqCst)) {
                            break Ok(response.clone());
                        }
                    }
                    Err(e) => break Err(e),
                }
            }
            () = cancel.cancelled(), if stopped_at.is_none() => {
                stopped_at = Some(Instant::now());
                closed = stop_turn(conn, session, thread, &harness.id).await;
            }
            // An agent that ignores `session/cancel` would leave the turn open forever: end its process tree,
            // and end the turn here.
            () = async { match kill_at { Some(at) => tokio::time::sleep_until(at).await, None => std::future::pending().await } } => {
                if let Some(pid) = conn.pid() {
                    kill_tree(pid).await;
                }
                // Its session died with it, so the next turn starts a new one.
                *conn.session.lock().await = None;
                closed = true;
                if !thread.starts_with(DELEGATE) {
                    forget_session(&session_key(thread, &harness.id), session);
                }
                conn.alive.store(false, Ordering::SeqCst);
                break Ok(json!({ "stopReason": "cancelled" }));
            }
            // A dialog that closed after the session went idle ends the turn too: the last update may have
            // arrived under the dialog.
            _ = settle.tick(), if follows_work => {
                if turn_settled(updates.work.as_deref(), accepted || stopped_at.is_some(), waiting.load(Ordering::SeqCst)) {
                    break Ok(response.clone());
                }
            }
            Some(message) = incoming.recv() => match message {
                // Each is answered on a task of its own: a dialog waiting on the user must not hold up the
                // agent's other updates, or Stop.
                Incoming::Permission { id, params } => {
                    if updates.only_looks(conn, &params) {
                        let allow = permission_outcome(options_of(&params), true);
                        let conn = conn.clone();
                        tokio::spawn(async move {
                            let _ = conn.reply(id, allow).await;
                        });
                        continue;
                    }
                    let known_kind = call_id(&params).and_then(|call| updates.kind_of(call));
                    waiting.fetch_add(1, Ordering::SeqCst);
                    let (conn, events, cancel, waiting) = (conn.clone(), events.clone(), cancel.clone(), waiting.clone());
                    let who = harness.name.clone();
                    let modes = (request.plan_mode, request.bypass);
                    tokio::spawn(async move {
                        answer_permission(conn, who, events, cancel, id, params, known_kind, modes).await;
                        waiting.fetch_sub(1, Ordering::SeqCst);
                    });
                }
                // A form: Vivianne has nowhere to show one, so it is declined and the agent goes on without it.
                Incoming::Elicitation { id } => {
                    trace(&harness.name, "declined a form it can't show");
                    let conn = conn.clone();
                    tokio::spawn(async move {
                        let _ = conn.reply(id, json!({ "action": "decline" })).await;
                    });
                }
                Incoming::Update(params) => {
                    if another_sessions_state(&params, session) { continue }
                    let Some(update) = params.get("update") else { continue };
                    for event in updates.apply(conn, update) {
                        reply.hear(&event);
                        let _ = events.send(event);
                    }
                    if follows_work && turn_settled(updates.work.as_deref(), accepted || stopped_at.is_some(), waiting.load(Ordering::SeqCst)) {
                        break Ok(response.clone());
                    }
                }
            },
        }
    };
    // The answer to `session/prompt` can be taken before updates the agent sent ahead of it. They were read first,
    // so they are queued here, and they are this turn's.
    while let Ok(message) = incoming.try_recv() {
        let Incoming::Update(params) = message else {
            continue;
        };
        if another_sessions_state(&params, session) {
            continue;
        }
        let Some(update) = params.get("update") else {
            continue;
        };
        for event in updates.apply(conn, update) {
            reply.hear(&event);
            let _ = events.send(event);
        }
    }
    *conn
        .sink
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    for event in updates.stop_open() {
        let _ = events.send(event);
    }

    let outcome = outcome_of(conn, harness, &answer, &updates, stopped_at.is_some()).await;
    // This turn's tokens and cost, reported for whoever knows the thread to record.
    if let Ok(result) = &answer
        && let Some(spent) = turn_spent(
            conn,
            harness,
            updates.idle_usage.as_ref().unwrap_or(result),
            updates.cost,
            updates.model.take(),
        )
    {
        let _ = events.send(AcpEvent::Usage(spent));
    }
    // What it has seen of the thread now: everything up to and including this exchange.
    let seen = request.earlier.len() + 1 + usize::from(!reply.text.is_empty());
    conn.seen.store(seen, Ordering::SeqCst);
    if !closed && !thread.starts_with(DELEGATE) {
        save_session(&session_key(thread, &harness.id), session, seen);
    }
    TurnEnd {
        outcome,
        reply: reply.text,
    }
}

/// What the end of the turn means: finished, stopped, or failed and why.
pub(super) async fn outcome_of(
    conn: &Arc<Conn>,
    harness: &Harness,
    answer: &Result<Value, RpcError>,
    updates: &Updates,
    stopped: bool,
) -> Outcome {
    match answer {
        Ok(result) => {
            // A v2 turn's reason comes from the idle state that ended it; a v1 turn's from the answer to
            // `session/prompt`.
            let stop = updates
                .idle_reason
                .as_deref()
                .or_else(|| result.get("stopReason").and_then(Value::as_str))
                .unwrap_or("end_turn");
            match stop {
                "refusal" => Outcome::Failed(format!("{} declined to continue.", harness.name)),
                "max_tokens" | "max_turn_requests" => Outcome::Failed(format!(
                    "{} stopped: it hit its limit ({stop}).",
                    harness.name
                )),
                // After a Stop the turn is the user's, not a failure.
                "error" if !stopped => {
                    let why = updates
                        .idle_error
                        .as_ref()
                        .and_then(|e| e.get("message"))
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let said = if why.is_empty() {
                        format!("{} stopped: something went wrong.", harness.name)
                    } else if looks_unauthenticated(why) {
                        needs_sign_in(harness, why)
                    } else {
                        format!("{}: {why}", harness.name)
                    };
                    Outcome::Failed(with_stderr(conn, said).await)
                }
                "cancelled" | "error" => Outcome::Stopped,
                _ => Outcome::Finished,
            }
        }
        Err(e) => {
            if stopped {
                // A turn that fails after Stop was stopped, not broken: the process usually dies because Stop
                // ended it, and saying so as an error would blame the user for their own Stop.
                trace(
                    &harness.name,
                    format!("the stopped turn's answer failed: {e}"),
                );
                return Outcome::Stopped;
            }
            // A turn that fails because the agent isn't signed in says how to fix it.
            let said = if e.is_auth_required() || looks_unauthenticated(&e.message) {
                needs_sign_in(harness, &e.message)
            } else {
                format!("{}: {e}", harness.name)
            };
            Outcome::Failed(with_stderr(conn, said).await)
        }
    }
}

/// What the agent said on the way out explains a failure it didn't name.
pub(super) async fn with_stderr(conn: &Conn, mut said: String) -> String {
    if !conn.is_alive() {
        let tail = stderr::excerpt(conn).await;
        if !tail.is_empty() {
            said.push_str("\n\n");
            said.push_str(&tail);
        }
    }
    said
}

/// This turn's share of the session's cost, and its tokens, as what the agent spent. `None` when it reported
/// neither. The cost is `None` when the agent gave no figure: unknown, not zero.
pub(super) fn turn_spent(
    conn: &Conn,
    harness: &Harness,
    result: &Value,
    cost_now: Option<f64>,
    said_model: Option<String>,
) -> Option<Spent> {
    let share = cost_now.map(|now| {
        let mut last = conn
            .cost
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let share = (now - *last).max(0.0);
        *last = now;
        share
    });
    let usage = turn_usage(result, share)?;
    // The agent's own model is part of the usage key (`<agent>/<model>`), so what was used inside a coding agent
    // can be told apart; an agent that has not said which model it uses is counted under its own name.
    let model = said_model.or_else(|| {
        super::super::info::current_model(
            &conn
                .info
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    });
    Some(Spent {
        provider: super::super::PROVIDER.to_owned(),
        model: model.map_or_else(|| harness.id.clone(), |m| format!("{}/{m}", harness.id)),
        input: u64::from(usage.input),
        output: u64::from(usage.output),
        cache_read: u64::from(usage.cache_read),
        cache_write: u64::from(usage.cache_write),
        cost: usage.cost.map(|c| c.total),
    })
}
