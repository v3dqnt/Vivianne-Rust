//! What each call does: `hello`, the grant check, and agent sessions. The newer services are in [`super::more`].

use std::sync::{Arc, PoisonError};

use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{Conn, Session, Shared, more, new_secret, now};
use crate::audit::Line;
use crate::grants::{Grants, HelloOutcome, id_ok};
use crate::server::RunSpec;
use crate::wire::{self, Hello, HelloResult, SessionEvent, SessionRef, SessionStart, Status, code};
use crate::{API_VERSION, Capability};

/// One message in, at most one answer out. Events for runs go out through `out` as they happen.
pub(super) fn handle(shared: &Arc<Shared>, conn: &mut Conn, text: &str) -> Option<String> {
    let parse_error = || wire::err(&Value::Null, code::PARSE, "not a JSON-RPC message");
    let Ok(raw) = serde_json::from_str::<Value>(text) else {
        return Some(parse_error());
    };
    if raw.get("method").is_none() {
        // An app's answer to a tool call; anything else without a method is ignored (R5.3).
        if let (Some(app), Some(id)) = (conn.app.as_deref(), raw["id"].as_str()) {
            let result = match raw.get("error") {
                Some(e) => Err(e["message"]
                    .as_str()
                    .unwrap_or("the tool failed")
                    .to_owned()),
                None => Ok(raw.get("result").cloned().unwrap_or(Value::Null)),
            };
            shared.broker.answer(app, conn.id, id, result);
        }
        return None;
    }
    let Ok(req) = serde_json::from_value::<wire::Request>(raw) else {
        return Some(parse_error());
    };
    let id = req.id.clone()?;
    if conn.host || (conn.app.is_none() && req.method == "host.hello") {
        return more::host(shared, conn, id, &req);
    }
    let paired = conn.paired.clone();
    let app = &mut conn.app;
    let out = &conn.out;
    // A call that acts is logged before it acts; if that cannot be written, it does not happen.
    if let Some(me) = app.as_deref()
        && !matches!(req.method.as_str(), "hello" | "ping")
        && shared
            .audit
            .write(&Line {
                at: now(),
                app: me,
                what: &req.method,
                outcome: "asked",
                session: None,
            })
            .is_err()
    {
        return Some(wire::err(
            &id,
            code::RUN,
            "the audit log could not be written",
        ));
    }
    if let Some(me) = app.clone()
        && more::is_later(&req.method)
    {
        more::later(
            shared,
            (&me, paired.as_deref()),
            conn.out.clone(),
            conn.cancel.clone(),
            conn.id,
            id,
            req,
        );
        return None;
    }
    let result = match req.method.as_str() {
        "hello" => hello(shared, app, &mut conn.paired, &req.params),
        "ping" => Ok(json!("pong")),
        method => match app.clone() {
            None => Err((code::UNAUTHORIZED, "call hello first".to_owned())),
            Some(me) => call(
                shared,
                (&me, paired.as_deref()),
                method,
                &req.params,
                out,
                &conn.cancel,
            ),
        },
    };
    let who = app.clone().unwrap_or_else(|| "-".to_owned());
    let outcome = match &result {
        Ok(_) => "ok".to_owned(),
        Err((c, _)) => c.to_string(),
    };
    // How it ended. The call already ran (and was logged as asked), so a failure here only goes unrecorded.
    let _ = shared.audit.write(&Line {
        at: now(),
        app: &who,
        what: &req.method,
        outcome: &outcome,
        session: None,
    });
    Some(match result {
        Ok(v) => wire::ok(&id, &v),
        Err((c, m)) => wire::err(&id, c, &m),
    })
}

/// Sessions one app may have running at once.
const MAX_RUNNING: usize = 4;

/// Counts `tokens` a session of `me` spent today; what is left.
fn charge(shared: &Shared, me: &str, tokens: u64) -> u64 {
    let day = crate::grants::today();
    Grants::update(&shared.home, |g| {
        g.spend(me, day, tokens);
        Ok((g.tokens_left(me, day), true))
    })
    .unwrap_or(0)
}

pub(super) type Answer = Result<Value, (i64, String)>;

/// The grants, when `me` is approved; why not, otherwise.
/// `paired` is the pairing the asking connection proved; `None` only for a host acting on an app's behalf.
pub(super) fn approved(
    shared: &Shared,
    me: &str,
    paired: Option<&str>,
) -> Result<Grants, (i64, String)> {
    let grants = Grants::load(&shared.home).map_err(|e| (code::RUN, e))?;
    if let Some(paired) = paired
        && grants.apps.get(me).is_none_or(|a| a.token_sha256 != paired)
    {
        return Err((
            code::UNAUTHORIZED,
            "this app was paired again since this connection said hello".to_owned(),
        ));
    }
    match grants.status(me) {
        Some(Status::Approved) => {}
        Some(Status::Pending) => {
            return Err((
                code::PENDING,
                "waiting for the person to approve this app".to_owned(),
            ));
        }
        Some(Status::Disabled) => {
            return Err((
                code::DISABLED,
                "the person switched this app off".to_owned(),
            ));
        }
        None => return Err((code::UNAUTHORIZED, "this app is not paired".to_owned())),
    }
    Ok(grants)
}

fn hello(
    shared: &Arc<Shared>,
    app: &mut Option<String>,
    paired: &mut Option<String>,
    params: &Value,
) -> Answer {
    let h: Hello =
        serde_json::from_value(params.clone()).map_err(|e| (code::PARAMS, e.to_string()))?;
    if h.api_version != API_VERSION {
        return Err((
            code::VERSION,
            format!("this Vivianne speaks app API {API_VERSION}"),
        ));
    }
    // One connection is one app.
    if app.as_ref().is_some_and(|a| *a != h.manifest.id) {
        return Err((
            code::UNAUTHORIZED,
            "this connection already said hello as another app".to_owned(),
        ));
    }
    if !id_ok(&h.manifest.id) {
        return Err((
            code::PARAMS,
            "manifest.id: lowercase letters, digits, - and . only".to_owned(),
        ));
    }
    // Under the grants lock, so an app's `hello` can never undo a `viv apps disable` saved in between.
    let (outcome, grants) = Grants::update(&shared.home, |g| {
        let before = g.clone();
        let outcome = g.hello(&h.manifest, h.token.as_deref(), &new_secret(32));
        let changed = *g != before;
        Ok(((outcome, g.clone()), changed))
    })
    .map_err(|e| (code::RUN, e))?;
    let token = match outcome {
        HelloOutcome::Refused => {
            return Err((
                code::UNAUTHORIZED,
                "unknown token for this app id".to_owned(),
            ));
        }
        HelloOutcome::Paired { token } => Some(token),
        HelloOutcome::Known => None,
    };
    let entry = &grants.apps[&h.manifest.id];
    *app = Some(h.manifest.id.clone());
    *paired = Some(entry.token_sha256.clone());
    let result = HelloResult {
        api_version: API_VERSION,
        status: entry.status,
        token,
        granted: entry.granted.clone(),
        not_granted: entry
            .requested
            .iter()
            .copied()
            .filter(|c| !entry.granted.contains(c))
            .collect(),
        projects: entry.projects.clone(),
        pairing_code: crate::grants::pairing_code(&entry.token_sha256),
    };
    serde_json::to_value(result).map_err(|e| (code::RUN, e.to_string()))
}

fn call(
    shared: &Arc<Shared>,
    (me, paired): (&str, Option<&str>),
    method: &str,
    params: &Value,
    out: &mpsc::UnboundedSender<String>,
    conn_cancel: &CancellationToken,
) -> Answer {
    let grants = approved(shared, me, paired)?;
    match method {
        "session.start" => {
            need(&grants, me, Capability::AgentSessions)?;
            let p: SessionStart = serde_json::from_value(params.clone())
                .map_err(|e| (code::PARAMS, e.to_string()))?;
            // A session runs on the person's keys: it needs the model grant and tokens left today.
            need(&grants, me, Capability::ModelRouting)?;
            if grants.tokens_left(me, crate::grants::today()) == 0 {
                return Err((
                    code::LIMIT,
                    "this app's tokens for today are spent".to_owned(),
                ));
            }
            start(shared, &grants, me, p, out, conn_cancel)
        }
        "session.cancel" => {
            need(&grants, me, Capability::AgentSessions)?;
            let p: SessionRef = serde_json::from_value(params.clone())
                .map_err(|e| (code::PARAMS, e.to_string()))?;
            let sessions = shared
                .sessions
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            match sessions.get(&p.session_id) {
                Some(s) if s.app == me => {
                    if let Some(c) = &s.cancel {
                        c.cancel();
                    }
                    Ok(json!({}))
                }
                _ => Err((code::SESSION, "not one of this app's sessions".to_owned())),
            }
        }
        _ => Err((code::METHOD, format!("no method {method}"))),
    }
}

pub(super) fn need(grants: &Grants, me: &str, cap: Capability) -> Result<(), (i64, String)> {
    if grants.allows(me, cap) {
        Ok(())
    } else {
        Err((code::FORBIDDEN, format!("not granted: {}", cap.wire_name())))
    }
}

#[allow(clippy::too_many_lines)]
fn start(
    shared: &Arc<Shared>,
    grants: &Grants,
    me: &str,
    p: SessionStart,
    out: &mpsc::UnboundedSender<String>,
    conn_cancel: &CancellationToken,
) -> Answer {
    let workspace = std::fs::canonicalize(&p.workspace)
        .map(crate::grants::plain_path)
        .map_err(|_| (code::WORKSPACE, "not a folder".to_owned()))?;
    if !grants.allows_workspace(me, &workspace.display().to_string()) {
        return Err((
            code::WORKSPACE,
            "not one of the folders this app was given".to_owned(),
        ));
    }
    // A run stops when the connection that started it closes.
    let cancel = conn_cancel.child_token();
    let session_id = {
        let mut sessions = shared
            .sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let running = sessions
            .values()
            .filter(|s| s.app == me && s.cancel.is_some())
            .count();
        if running >= MAX_RUNNING {
            return Err((
                code::SESSION,
                format!("at most {MAX_RUNNING} sessions run at once"),
            ));
        }
        let id = match p.session_id {
            Some(id) => match sessions.get(&id) {
                Some(s) if s.app == me && s.cancel.is_none() => id,
                Some(s) if s.app == me => {
                    return Err((code::SESSION, "that session is still running".to_owned()));
                }
                None if super::sessions::owned_by(&shared.home, &id, me) => id,
                _ => return Err((code::SESSION, "not one of this app's sessions".to_owned())),
            },
            None => format!("app-{}", new_secret(12)),
        };
        super::sessions::remember(&shared.home, &id, me);
        sessions.insert(
            id.clone(),
            Session {
                app: me.to_owned(),
                cancel: Some(cancel.clone()),
            },
        );
        id
    };
    let spec = RunSpec {
        app: me.to_owned(),
        session_id: session_id.clone(),
        workspace,
        provider: p.provider,
        model: p.model,
        prompt: p.prompt,
        home: shared.home.clone(),
        network: grants.allows(me, Capability::Network),
        write_outside: grants.allows(me, Capability::WriteOutsideProject),
    };
    let (events, mut rx) = mpsc::unbounded_channel();
    let stop_run = cancel.clone();
    if let Err(e) = shared.runner.start(spec, events, cancel) {
        shared
            .sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&session_id);
        return Err((code::RUN, e));
    }
    let (shared, out, me, sid) = (
        shared.clone(),
        out.clone(),
        me.to_owned(),
        session_id.clone(),
    );
    tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            // A session runs on the person's keys: each model call is counted, and the run stops when today's
            // tokens are spent.
            if let SessionEvent::Usage { input, output } = &event
                && charge(&shared, &me, input + output) == 0
            {
                stop_run.cancel();
            }
            let tool = match &event {
                SessionEvent::ToolEnd { name, is_error } => Some((
                    format!("tool:{name}"),
                    if *is_error { "error" } else { "ok" },
                )),
                SessionEvent::ApprovalRefused { title } => {
                    Some((format!("tool:{title}"), "refused"))
                }
                _ => None,
            };
            // A tool run that cannot be logged stops the session.
            if let Some((what, outcome)) = tool
                && shared
                    .audit
                    .write(&Line {
                        at: now(),
                        app: &me,
                        what: &what,
                        outcome,
                        session: Some(&sid),
                    })
                    .is_err()
            {
                stop_run.cancel();
            }
            let last = event.is_last();
            let _ = out.send(wire::notify(
                "session.event",
                &json!({ "session_id": sid, "event": event }),
            ));
            if last {
                if let Some(s) = shared
                    .sessions
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get_mut(&sid)
                {
                    s.cancel = None;
                }
                break;
            }
        }
    });
    Ok(json!({ "session_id": session_id }))
}
