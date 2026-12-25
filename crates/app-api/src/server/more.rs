//! The services beyond sessions: models (`model.complete`), project memory (`memory.write`, `memory.search`), the
//! tools an app offers (`tools.register`), and the host side that lets the person's agent call them (`host.hello`,
//! `tools.list`, `tools.call`, used by `viv apps mcp`).
//!
//! These wait on a model, the memory store or another app, so each runs as its own task and answers through the
//! connection's outbox; the connection keeps reading meanwhile (it must, to receive an app's tool answers).

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::calls::{Answer, approved, need};
use super::{Conn, Shared, now};
use crate::Capability;
use crate::audit::Line;
use crate::grants::{Grants, plain_path, same, today};
use crate::wire::{
    self, Complete, HostHello, MAX_MEMORY_CHARS, MAX_OUTPUT_TOKENS, MemorySearch, MemoryWrite,
    ToolCall, ToolsRegister, code,
};

/// Methods answered later, by a task of their own.
pub(super) fn is_later(method: &str) -> bool {
    matches!(
        method,
        "model.complete"
            | "memory.write"
            | "memory.search"
            | "tools.register"
            | "panel.set"
            | "panel.clear"
            | "panel.actions"
            | "store.dir"
    )
}

#[derive(serde::Deserialize)]
struct StoreDir {
    #[serde(default)]
    project: Option<String>,
}

#[derive(serde::Deserialize)]
struct PanelSet {
    title: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    columns: Vec<crate::panels::Column>,
}

fn params<T: serde::de::DeserializeOwned>(req: &wire::Request) -> Result<T, (i64, String)> {
    serde_json::from_value(req.params.clone()).map_err(|e| (code::PARAMS, e.to_string()))
}

/// `workspace`, canonical, when it is one of `me`'s folders.
fn workspace(grants: &Grants, me: &str, workspace: &str) -> Result<PathBuf, (i64, String)> {
    let path = std::fs::canonicalize(workspace)
        .map(plain_path)
        .map_err(|_| (code::WORKSPACE, "not a folder".to_owned()))?;
    if grants.allows_workspace(me, &path.display().to_string()) {
        Ok(path)
    } else {
        Err((
            code::WORKSPACE,
            "not one of the folders this app was given".to_owned(),
        ))
    }
}

fn audit(shared: &Shared, app: &str, what: &str, outcome: &str) {
    let _ = shared.audit.write(&Line {
        at: now(),
        app,
        what,
        outcome,
        session: None,
    });
}

/// Checks the call now, runs it later, answers through `out`.
#[allow(clippy::too_many_arguments, clippy::needless_pass_by_value)]
pub(super) fn later(
    shared: &Arc<Shared>,
    (me, paired): (&str, Option<&str>),
    out: mpsc::UnboundedSender<String>,
    cancel: CancellationToken,
    conn: u64,
    id: Value,
    req: wire::Request,
) {
    let job = prepare(shared, (me, paired), &out, &cancel, conn, &id, &req);
    let (shared, me, method) = (shared.clone(), me.to_owned(), req.method);
    tokio::spawn(async move {
        let answer = match job {
            Ok(job) => job.await,
            Err(e) => Err(e),
        };
        let outcome = match &answer {
            Ok((_, note)) if note.is_empty() => "ok".to_owned(),
            Ok((_, note)) => format!("ok {note}"),
            Err((c, _)) => c.to_string(),
        };
        audit(&shared, &me, &method, &outcome);
        let _ = out.send(match answer {
            Ok((v, _)) => wire::ok(&id, &v),
            Err((c, m)) => wire::err(&id, c, &m),
        });
    });
}

/// A value, and a note for the audit line (token counts; never text).
type Job = std::pin::Pin<
    Box<dyn std::future::Future<Output = Result<(Value, String), (i64, String)>> + Send>,
>;

fn prepare(
    shared: &Arc<Shared>,
    (me, paired): (&str, Option<&str>),
    out: &mpsc::UnboundedSender<String>,
    cancel: &CancellationToken,
    conn: u64,
    id: &Value,
    req: &wire::Request,
) -> Result<Job, (i64, String)> {
    let grants = approved(shared, me, paired)?;
    let shared = shared.clone();
    let me = me.to_owned();
    match req.method.as_str() {
        "model.complete" => {
            need(&grants, &me, Capability::ModelRouting)?;
            let mut c: Complete = params(req)?;
            let day = today();
            // The prompt, counted roughly (about three bytes a token), and the most the answer may take are
            // reserved before the model is asked, under the grants lock: requests sent at once cannot each spend
            // what is left. What was not used is given back when the answer is in.
            let asked = c.messages.iter().map(|m| m.text.len()).sum::<usize>()
                + c.system.as_deref().map_or(0, str::len);
            let input = (asked as u64).div_ceil(3);
            let wanted = c
                .max_tokens
                .unwrap_or(MAX_OUTPUT_TOKENS)
                .clamp(1, MAX_OUTPUT_TOKENS);
            let reserved = Grants::update(&shared.home, |g| {
                let left = g.tokens_left(&me, day);
                if left <= input {
                    return Ok((None, false));
                }
                let out = wanted.min(left - input);
                g.spend(&me, day, input + out);
                Ok((Some(out), true))
            })
            .map_err(|e| (code::RUN, e))?;
            let Some(out_cap) = reserved else {
                return Err((
                    code::LIMIT,
                    "this app's tokens for today are spent".to_owned(),
                ));
            };
            let reservation = input + out_cap;
            c.max_tokens = Some(out_cap);
            let (deltas, mut rx) = mpsc::unbounded_channel::<String>();
            let (out, rid) = (out.clone(), id.clone());
            tokio::spawn(async move {
                while let Some(text) = rx.recv().await {
                    let _ = out.send(wire::notify(
                        "model.delta",
                        &json!({ "request_id": rid, "text": text }),
                    ));
                }
            });
            let run = shared.runner.complete(c, deltas, cancel.child_token());
            Ok(Box::pin(async move {
                // A failed or cut-off request keeps its whole reservation (it may have been billed).
                let done = run.await.map_err(|e| (code::RUN, e))?;
                let used = done.input_tokens + done.output_tokens;
                // A cut answer may have been billed past what the stream showed: it keeps its whole reservation.
                let used = if done.cut {
                    used.max(reservation)
                } else {
                    used
                };
                let _ = Grants::update(&shared.home, |g| {
                    g.settle(&me, day, reservation, used);
                    Ok(((), true))
                });
                let note = format!("in={} out={}", done.input_tokens, done.output_tokens);
                Ok((serde_json::to_value(done).unwrap_or_default(), note))
            }))
        }
        "memory.write" => {
            need(&grants, &me, Capability::Memory)?;
            let w: MemoryWrite = params(req)?;
            let folder = workspace(&grants, &me, &w.workspace)?;
            let text = w.text.trim().to_owned();
            if text.is_empty() || text.chars().count() > MAX_MEMORY_CHARS {
                return Err((
                    code::PARAMS,
                    format!("text: 1 to {MAX_MEMORY_CHARS} characters"),
                ));
            }
            let run = shared.runner.remember(folder, me, text);
            Ok(Box::pin(async move {
                run.await.map_err(|e| (code::RUN, e))?;
                Ok((json!({}), String::new()))
            }))
        }
        "memory.search" => {
            need(&grants, &me, Capability::Memory)?;
            let q: MemorySearch = params(req)?;
            let folder = workspace(&grants, &me, &q.workspace)?;
            let limit = q.limit.unwrap_or(5).clamp(1, 20);
            let run = shared.runner.recall(folder, q.query, limit);
            Ok(Box::pin(async move {
                let found = run.await.map_err(|e| (code::RUN, e))?;
                Ok((json!({ "memories": found }), String::new()))
            }))
        }
        "panel.set" => {
            need(&grants, &me, Capability::Panels)?;
            let p: PanelSet = params(req)?;
            crate::panels::set(&shared.home, &me, &p.title, &p.text, p.columns)
                .map_err(|e| (code::PARAMS, e))?;
            Ok(Box::pin(async move { Ok((json!({}), String::new())) }))
        }
        "panel.actions" => {
            need(&grants, &me, Capability::Panels)?;
            let taken = crate::panels::take_presses(&shared.home, &me);
            Ok(Box::pin(async move {
                Ok((json!({ "presses": taken }), String::new()))
            }))
        }
        "store.dir" => {
            let q: StoreDir = params(req)?;
            let dir = match q.project {
                Some(project) => {
                    let folder = workspace(&grants, &me, &project)?;
                    crate::store::project_dir(&shared.home, &me, &folder)
                }
                None => crate::store::app_dir(&shared.home, &me),
            }
            .map_err(|e| (code::PARAMS, e))?;
            Ok(Box::pin(async move {
                Ok((json!({ "path": dir }), String::new()))
            }))
        }
        "panel.clear" => {
            need(&grants, &me, Capability::Panels)?;
            crate::panels::clear(&shared.home, &me);
            Ok(Box::pin(async move { Ok((json!({}), String::new())) }))
        }
        "tools.register" => {
            need(&grants, &me, Capability::Tools)?;
            let r: ToolsRegister = params(req)?;
            let tools = crate::broker::clean(r.tools).map_err(|e| (code::PARAMS, e))?;
            let count = tools.len();
            shared.broker.offer(&me, conn, tools, out.clone());
            Ok(Box::pin(async move {
                Ok((json!({ "registered": count }), String::new()))
            }))
        }
        method => Err((code::METHOD, format!("no method {method}"))),
    }
}

/// A host's call: `host.hello` first, then `tools.list` and `tools.call`.
pub(super) fn host(
    shared: &Arc<Shared>,
    conn: &mut Conn,
    id: Value,
    req: &wire::Request,
) -> Option<String> {
    let answer: Answer = match (conn.host, req.method.as_str()) {
        (false, "host.hello") => match params::<HostHello>(req) {
            Ok(h) if same(&h.token, &shared.host_token) => {
                conn.host = true;
                Ok(json!({ "api_version": crate::API_VERSION }))
            }
            Ok(_) => Err((
                code::UNAUTHORIZED,
                "not this Vivianne's host token".to_owned(),
            )),
            Err(e) => Err(e),
        },
        (true, "ping") => Ok(json!("pong")),
        (true, "tools.list") => {
            let workspace = req.params["workspace"].as_str().map(str::to_owned);
            Ok(json!({ "tools": tool_list(shared, workspace.as_deref()) }))
        }
        (true, "tools.call") => {
            let shared = shared.clone();
            let (out, req) = (conn.out.clone(), req.clone());
            tokio::spawn(async move {
                let answer = call_tool(&shared, &req).await;
                let _ = out.send(match answer {
                    Ok(v) => wire::ok(&id, &v),
                    Err((c, m)) => wire::err(&id, c, &m),
                });
            });
            return None;
        }
        (_, method) => Err((code::METHOD, format!("no host method {method}"))),
    };
    Some(match answer {
        Ok(v) => wire::ok(&id, &v),
        Err((c, m)) => wire::err(&id, c, &m),
    })
}

/// Whether `workspace` (the folder the asking agent works in) lies inside a folder `app` was approved for. Without a
/// workspace nothing is offered: it fails closed. Paths are compared as real paths, so `..` and links do not help.
pub(super) fn in_scope(grants: &Grants, app: &str, workspace: Option<&str>) -> bool {
    let work = workspace.map(real_path);
    in_scope_real(grants, app, work.as_deref())
}

fn real_path(p: &str) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p))
}

/// [`in_scope`] with the workspace already made a real path (once per list, not once per tool).
fn in_scope_real(grants: &Grants, app: &str, work: Option<&std::path::Path>) -> bool {
    // No folder known: nothing is offered (R4.2, fail closed).
    let Some(work) = work else {
        return false;
    };
    grants
        .apps
        .get(app)
        .is_some_and(|a| a.projects.iter().any(|p| work.starts_with(real_path(p))))
}

/// The tools of apps still approved with `tools`, named `<app>__<tool>`, each description saying whose it is.
fn tool_list(shared: &Shared, workspace: Option<&str>) -> Vec<Value> {
    let work = workspace.map(real_path);
    let grants = Grants::load(&shared.home).unwrap_or_default();
    shared
        .broker
        .list()
        .into_iter()
        .filter(|(app, _)| grants.allows(app, Capability::Tools))
        .filter(|(app, _)| in_scope_real(&grants, app, work.as_deref()))
        .map(|(app, t)| {
            let who = grants
                .apps
                .get(&app)
                .map_or_else(|| app.clone(), |a| crate::broker::plain_text(&a.name, 64));
            json!({
                "name": format!("{app}__{}", t.name),
                "description": format!("From the micro-app {who}: {}", t.description),
                "input_schema": t.input_schema,
            })
        })
        .collect()
}

async fn call_tool(shared: &Arc<Shared>, req: &wire::Request) -> Answer {
    let c: ToolCall = params(req)?;
    let (app, tool) = c
        .name
        .split_once("__")
        .ok_or_else(|| (code::PARAMS, "name: <app>__<tool>".to_owned()))?;
    // Checked again at the call: an app switched off since the list was read gets nothing.
    let grants = approved(shared, app, None)?;
    need(&grants, app, Capability::Tools)?;
    if !in_scope(&grants, app, req.params["workspace"].as_str()) {
        return Err((
            code::WORKSPACE,
            "that app was not approved for this folder".to_owned(),
        ));
    }
    let what = format!("tool:{tool}");
    if shared
        .audit
        .write(&Line {
            at: now(),
            app,
            what: &what,
            outcome: "asked",
            session: None,
        })
        .is_err()
    {
        return Err((code::RUN, "the audit log could not be written".to_owned()));
    }
    let result = shared.broker.call(app, tool, c.arguments).await;
    audit(
        shared,
        app,
        &what,
        if result.is_ok() { "ok" } else { "error" },
    );
    result.map_err(|e| (code::TOOL, e))
}
