//! The micro-app API's runner: a micro-app session is an ordinary saved conversation, run like a remote run
//! ([`crate::run`]), always in Ask mode with this machine's own provider keys.
//!
//! An approval is put to the person (`viv apps approvals`, `allow`, `deny`), never to the app; no answer in time is a
//! refusal (R4.1, R4.2). A change outside the project folder, or a command, is refused unless the app was granted
//! `write_outside_project`; without `network` the run has no tool that reaches the network.

use std::sync::Arc;

use futures::StreamExt as _;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use vivianne_app_api::server::{Later, RunSpec, Runner};
use vivianne_app_api::wire::{ChatLine, Complete, Completion, SessionEvent, Speaker};
use vivianne_core::Mode;
use vivianne_core::{Message, Role, Thinking};
use vivianne_providers::{ChatEvent, ChatRequest};
use vivianne_runtime::AgentEvent;

#[derive(Debug, Default, Clone, Copy)]
pub struct AppRunner;

/// Serves the app API for `home` on 127.0.0.1:`port` (0 picks one) with [`AppRunner`] until `stop` fires. `ready` is
/// told the address once it listens. Refused while another server already answers for `home`. Used by `viv apps serve`
/// and by the desktop app, so both run the same server (R1.4).
pub async fn serve(
    home: &std::path::Path,
    port: u16,
    stop: CancellationToken,
    ready: impl FnOnce(std::net::SocketAddr),
) -> Result<(), String> {
    let bound = vivianne_app_api::server::bind(home, Arc::new(AppRunner), port).await?;
    ready(bound.addr());
    bound.run(stop).await;
    Ok(())
}

impl Runner for AppRunner {
    fn start(
        &self,
        spec: RunSpec,
        events: mpsc::UnboundedSender<SessionEvent>,
        cancel: CancellationToken,
    ) -> Result<(), String> {
        let provider = vivianne_providers::env::provider_for(&spec.provider)?;
        let built = Arc::new(crate::run::build_with_network(
            &spec.workspace,
            provider,
            &spec.provider,
            &spec.model,
            Some(confine_reads(spec.workspace.clone())),
            spec.network,
        ));
        tokio::spawn(async move {
            let (tx, mut rx) = mpsc::unbounded_channel();
            let relay = {
                let (built, events) = (built.clone(), events.clone());
                let (spec, cancel) = (spec.clone(), cancel.clone());
                tokio::spawn(async move {
                    let root = std::fs::canonicalize(&spec.workspace)
                        .unwrap_or_else(|_| spec.workspace.clone());
                    let mut started = std::collections::HashMap::new();
                    while let Some(event) = rx.recv().await {
                        match &event {
                            AgentEvent::ToolStart { id, name, args } => {
                                started.insert(id.clone(), (name.clone(), args.clone()));
                            }
                            AgentEvent::Approval { id, title } => {
                                let outside = started.get(id).is_none_or(|(name, args)| {
                                    changes_anywhere(name) || names_outside(&root, args)
                                });
                                if outside && !spec.write_outside {
                                    built.agent.answer(id, false);
                                    let _ = events.send(SessionEvent::ApprovalRefused {
                                        title: title.clone(),
                                    });
                                    continue;
                                }
                                let _ = events.send(SessionEvent::ApprovalAsked {
                                    title: title.clone(),
                                });
                                let (agent, events, spec, cancel) = (
                                    built.agent.clone(),
                                    events.clone(),
                                    spec.clone(),
                                    cancel.clone(),
                                );
                                let (id, title) = (id.clone(), title.clone());
                                tokio::spawn(async move {
                                    let allowed = vivianne_app_api::approvals::ask(
                                        &spec.home,
                                        &spec.app,
                                        &spec.session_id,
                                        &title,
                                        vivianne_app_api::approvals::WAIT,
                                        &cancel,
                                    )
                                    .await;
                                    agent.answer(&id, allowed);
                                    if !allowed {
                                        let _ =
                                            events.send(SessionEvent::ApprovalRefused { title });
                                    }
                                });
                                continue;
                            }
                            _ => {}
                        }
                        if let Some(e) = translate(&built.agent, &event) {
                            let _ = events.send(e);
                        }
                    }
                })
            };
            let workspace = spec.workspace.display().to_string();
            let turn = crate::run::Turn {
                thread_id: &spec.session_id,
                workspace: &workspace,
                provider: &spec.provider,
                model: &spec.model,
                mode: Mode::Ask,
                prompt: &spec.prompt,
                learn: false,
            };
            let result = crate::run::turn(&built, &turn, tx, &cancel).await;
            let _ = relay.await;
            let _ = events.send(match result {
                Ok(()) if cancel.is_cancelled() => SessionEvent::Stopped,
                Ok(()) => SessionEvent::Done,
                Err(message) => SessionEvent::Failed { message },
            });
        });
        Ok(())
    }

    fn complete(
        &self,
        req: Complete,
        deltas: mpsc::UnboundedSender<String>,
        cancel: CancellationToken,
    ) -> Later<Completion> {
        Box::pin(async move {
            let provider = vivianne_providers::env::provider_for(&req.provider)?;
            let request = ChatRequest {
                model: req.model.clone(),
                system: req.system.clone(),
                messages: req.messages.iter().map(message).collect(),
                tools: Vec::new(),
                // Reasoning would be billed before any text, out of reach of the cut below.
                thinking: Thinking::Off,
                images: Vec::new(),
            };
            let limit = req
                .max_tokens
                .unwrap_or(vivianne_app_api::wire::MAX_OUTPUT_TOKENS);
            let mut stream = provider.stream(&request).await.map_err(|e| e.to_string())?;
            let mut done = Completion::default();
            let mut usage_out = None;
            loop {
                let event = tokio::select! {
                    () = cancel.cancelled() => break,
                    e = stream.next() => e,
                };
                match event {
                    None | Some(Ok(ChatEvent::Done)) => break,
                    Some(Err(e)) => return Err(e.to_string()),
                    Some(Ok(ChatEvent::Text(t))) => {
                        done.text.push_str(&t);
                        let _ = deltas.send(t);
                        // About four characters a token: the request has no output limit, so it is cut here.
                        if rough_tokens(&done.text) >= limit {
                            done.cut = true;
                            break;
                        }
                    }
                    Some(Ok(ChatEvent::Usage(spent))) => {
                        done.input_tokens += spent.input + spent.cache_read + spent.cache_write;
                        usage_out = Some(usage_out.unwrap_or(0) + spent.output);
                    }
                    Some(Ok(_)) => {}
                }
            }
            // When the provider reported nothing (or was cut off first), count roughly so the allowance still moves.
            done.output_tokens = usage_out.unwrap_or_else(|| rough_tokens(&done.text));
            if done.input_tokens == 0 {
                let asked: String = req.messages.iter().map(|m| m.text.as_str()).collect();
                done.input_tokens =
                    rough_tokens(&asked) + req.system.as_deref().map_or(0, rough_tokens);
            }
            Ok(done)
        })
    }

    fn remember(&self, workspace: std::path::PathBuf, app: String, text: String) -> Later<()> {
        Box::pin(async move {
            vivianne_memory::apps::remember(&workspace.display().to_string(), &app, &text).await
        })
    }

    fn recall(
        &self,
        workspace: std::path::PathBuf,
        query: String,
        limit: usize,
    ) -> Later<Vec<String>> {
        Box::pin(async move {
            vivianne_memory::apps::search(&workspace.display().to_string(), &query, limit).await
        })
    }
}

fn message(line: &ChatLine) -> Message {
    let role = match line.role {
        Speaker::User => Role::User,
        Speaker::Assistant => Role::Assistant,
    };
    Message::new(role, line.text.clone())
}

/// About a token per three bytes: generous for English, close for scripts that take three bytes a character.
fn rough_tokens(text: &str) -> u64 {
    (text.len() as u64).div_ceil(3)
}

/// Refuses, after the fact and before the model sees it, any tool result whose call named a path outside `root`.
/// Ask mode stops every tool that changes things, but looking tools (read, list, search) run unasked, and without this
/// an app's session could read `~/.viv` (provider keys, the host token) and hand it back to the app.
fn confine_reads(root: std::path::PathBuf) -> vivianne_runtime::ResultFilter {
    let root = std::fs::canonicalize(&root).unwrap_or(root);
    vivianne_runtime::ResultFilter::new(move |call, result| {
        if names_outside(&root, &call.args) {
            vivianne_tools::ToolResult {
                content: "Refused: a micro-app's session may only look inside its project folder."
                    .to_owned(),
                is_error: true,
                details: None,
            }
        } else {
            result
        }
    })
}

/// Whether any string in `args` names a place outside `root`.
fn names_outside(root: &std::path::Path, args: &serde_json::Value) -> bool {
    use std::path::{Component, Path};
    match args {
        serde_json::Value::String(s) => {
            let t = s.trim();
            if t.starts_with('~') || t.starts_with("\\\\") {
                return true;
            }
            let path = Path::new(t);
            let joined = root.join(path);
            // A file that is not there yet: judged by its nearest existing parent, so a link out of the project
            // does not make a new file inside it look inside.
            let mut near = joined.as_path();
            while !near.exists() {
                match near.parent() {
                    Some(up) => near = up,
                    None => break,
                }
            }
            match std::fs::canonicalize(near) {
                Ok(real) if near != joined.as_path() && real.starts_with(root) => {
                    path.is_absolute()
                        || path.has_root()
                        || path
                            .components()
                            .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
                }
                Ok(real) => !real.starts_with(root),
                // Nothing there to follow: judged by its words.
                Err(_) => {
                    path.is_absolute()
                        || path.has_root()
                        || path
                            .components()
                            .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().any(|v| names_outside(root, v)),
        serde_json::Value::Object(map) => map.values().any(|v| names_outside(root, v)),
        _ => false,
    }
}

/// A tool that can change things anywhere on the machine, whatever its arguments say.
fn changes_anywhere(name: &str) -> bool {
    name == "shell"
        || name == "debug_run"
        || name.starts_with("terminal")
        || name.starts_with("job_")
}

/// What the app is told of an agent event. Approvals are put to the person before this (see `start`); one that reaches
/// here anyway is refused.
fn translate(agent: &vivianne_runtime::Agent, event: &AgentEvent) -> Option<SessionEvent> {
    match event {
        AgentEvent::Text(text) => Some(SessionEvent::Text { text: text.clone() }),
        AgentEvent::ToolStart { name, args, .. } => Some(SessionEvent::ToolStart {
            name: name.clone(),
            summary: crate::server::summary(args),
        }),
        AgentEvent::ToolEnd { name, is_error, .. } => Some(SessionEvent::ToolEnd {
            name: name.clone(),
            is_error: *is_error,
        }),
        AgentEvent::Usage {
            input,
            output,
            cache_read,
            cache_write,
            ..
        } => Some(SessionEvent::Usage {
            input: input + cache_read + cache_write,
            output: *output,
        }),
        AgentEvent::Approval { id, title } => {
            agent.answer(id, false);
            Some(SessionEvent::ApprovalRefused {
                title: title.clone(),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::names_outside;
    use serde_json::json;

    #[test]
    fn a_session_may_look_only_inside_its_project() {
        let base = std::env::temp_dir().join(format!("viv-confine-{}", std::process::id()));
        let root = base.join("project");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(base.join("secret.txt"), "k").unwrap();
        let root = std::fs::canonicalize(&root).unwrap();
        assert!(!names_outside(&root, &json!({ "path": "src" })));
        assert!(!names_outside(
            &root,
            &json!({ "pattern": "fn \\w+", "path": "." })
        ));
        assert!(names_outside(&root, &json!({ "path": "../secret.txt" })));
        assert!(names_outside(
            &root,
            &json!({ "paths": ["src", base.join("secret.txt").display().to_string()] })
        ));
        assert!(names_outside(
            &root,
            &json!({ "path": "~/.viv/credentials.json" })
        ));
        assert!(names_outside(&root, &json!({ "path": "/etc/passwd" })));
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod escape_tests {
    use super::{changes_anywhere, names_outside};
    use serde_json::json;

    #[test]
    fn a_new_file_behind_a_link_out_of_the_project_counts_as_outside() {
        let base = std::env::temp_dir().join(format!("viv-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("project");
        let out = base.join("elsewhere");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let root = std::fs::canonicalize(&root).unwrap();
        // A link may not be creatable (Windows without rights): the check below then just is not exercised.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&out, root.join("linkdir")).unwrap();
            assert!(names_outside(&root, &json!({ "path": "linkdir/new.txt" })));
        }
        assert!(!names_outside(&root, &json!({ "path": "src/new.txt" })));
        assert!(names_outside(&root, &json!({ "path": "../new.txt" })));
        assert!(changes_anywhere("debug_run") && changes_anywhere("shell"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
