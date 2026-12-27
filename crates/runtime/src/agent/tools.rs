use std::sync::atomic::Ordering;

use super::*;

/// The tools that only read a file they name.
const READS: [&str; 4] = ["read", "ls", "grep", "glob"];

impl Agent {
    /// The user's answer to an [`AgentEvent::Approval`]. `false` if nothing is waiting on `id` any more.
    pub fn answer(&self, id: &str, allow: bool) -> bool {
        let waiting = self
            .asking
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        waiting.is_some_and(|w| w.send(allow).is_ok())
    }

    /// Asks the user whether `call` may run, and waits. A dropped question (the run was stopped) counts as no.
    pub(super) async fn approved(
        &self,
        call: &ToolCall,
        events: &UnboundedSender<AgentEvent>,
    ) -> bool {
        self.approved_as(call, approval_title(call), events).await
    }

    /// [`Self::approved`], with a card that says `title`.
    async fn approved_as(
        &self,
        call: &ToolCall,
        title: String,
        events: &UnboundedSender<AgentEvent>,
    ) -> bool {
        // A bot has nobody to ask.
        if self.unattended.is_some() {
            return false;
        }
        let (tx, rx) = oneshot::channel();
        self.asking
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(call.id.clone(), tx);
        send(
            events,
            AgentEvent::Approval {
                id: call.id.clone(),
                title,
            },
        );
        rx.await.unwrap_or(false)
    }

    async fn hazardous(&self, call: &ToolCall) -> bool {
        let flagged = super::hazard::flags(&self.hazard, call).await;
        if flagged {
            self.each_time(&call.id);
        }
        flagged
    }

    fn each_time(&self, id: &str) {
        self.each_time
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id.to_owned());
    }

    /// Whether a yes to this call may not stand for later ones.
    #[must_use]
    pub fn must_ask_each_time(&self, id: &str) -> bool {
        self.each_time
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(id)
    }

    /// This agent does a job given from elsewhere (`vivianne_core::delegated`). It asks as ever, save for the closed
    /// list of what such a job does unasked.
    pub fn set_delegated(&self) {
        self.delegated.store(true, Ordering::Relaxed);
    }

    /// With [`Self::set_delegated`]: nothing is changed or run unasked, not even what the closed list would let.
    pub fn set_asks_all(&self) {
        self.asks_all.store(true, Ordering::Relaxed);
    }

    /// `invalid arguments: …` when the model's arguments do not fit the tool's parameter schema. A tool of a connected
    /// MCP server is left to that server, and a tool this box does not know is answered as unknown later.
    pub(super) fn invalid_arguments(&self, call: &ToolCall) -> Option<String> {
        if call.name.starts_with("mcp__") {
            return None;
        }
        let definition = self
            .tools
            .definitions()
            .into_iter()
            .find(|d| d.name == call.name)?;
        vivianne_tools::validate::invalid_arguments(&definition.parameters, &call.args)
    }

    /// Runs the step's calls and adds each answer to `history` in the order the model gave them. A run of calls to
    /// tools that only read overlaps (at most [`MAX_PARALLEL_TOOLS`] at once); anything else is a barrier that runs
    /// alone once everything before it has settled. `true` if the run was stopped, in which case the calls that did
    /// not finish are answered as cancelled.
    pub(super) async fn run_tools(
        &self,
        calls: &[ToolCall],
        history: &mut Vec<Message>,
        events: &UnboundedSender<AgentEvent>,
        cancel: &CancellationToken,
        (attempts, repeats, writes, turn): (
            &mut Attempts,
            &mut Repeats,
            &mut crate::write_cap::Writes,
            Option<&crate::edits::Turn>,
        ),
    ) -> bool {
        let mut stopped = false;
        let mut seen = Vec::new();
        // A bot's calls are judged together, so nothing runs beside a call that ends the run.
        let verdicts = self.unattended().map(|mut policy| {
            let batch: Vec<_> = calls.iter().map(|c| (c.name.as_str(), &c.args)).collect();
            policy.admit(&batch)
        });
        let mut next = 0;
        while next < calls.len() {
            let overlapping = vivianne_core::is_parallel_safe(&calls[next].name);
            let end = if overlapping {
                calls[next..]
                    .iter()
                    .take(MAX_PARALLEL_TOOLS)
                    .take_while(|call| vivianne_core::is_parallel_safe(&call.name))
                    .count()
                    + next
            } else {
                next + 1
            };
            let group = &calls[next..end];
            // Past the turn's limit on memory writes, the call is answered and not run.
            let refused: Vec<Option<String>> =
                group.iter().map(|call| writes.refuse(call)).collect();
            let refused: Vec<Option<String>> = refused
                .into_iter()
                .enumerate()
                .map(|(at, why)| {
                    let verdict = verdicts.as_ref().map(|v| v[next + at]);
                    verdict.and_then(|v| self.held_back(v)).or(why)
                })
                .collect();
            let answers = if stopped {
                vec![None; group.len()]
            } else {
                futures::future::join_all(group.iter().zip(&refused).map(
                    |(call, refused)| async move {
                        if let Some(why) = refused {
                            return Some(Self::refuse_call(call, why, events));
                        }
                        tokio::select! {
                            () = cancel.cancelled() => None,
                            answer = self.run_tool(call, events, turn) => Some(answer),
                        }
                    },
                ))
                .await
            };
            for (call, answer) in group.iter().zip(answers) {
                let finished = answer.is_some();
                stopped |= !finished;
                let mut answer = answer
                    .unwrap_or_else(|| Message::tool_result(&call.id, CANCELLED_TOOL.to_owned()));
                if finished {
                    if let Some(error) = answer.text.strip_prefix("error: ") {
                        if let Some(note) = attempts.failed(call, error) {
                            answer.text.push_str(&note);
                        }
                    } else {
                        attempts.succeeded(call);
                    }
                    if let Some(note) = repeats.observe(call) {
                        answer.text.push_str(&note);
                    }
                }
                // Stamped when it is added, so a conversation's tool time can be read back from it.
                answer.at = Some(crate::workspace_context::now_ms());
                history.push(answer);
            }
            seen.extend(vivianne_tools::pictures::take());
            next = end;
        }
        // A picture a tool saw goes to the model after every result of this turn (a user message must not come between
        // a call and its answer), as one message from the app.
        if let (Some(store), false) = (&self.attachments, seen.is_empty()) {
            if let Some(mut message) = crate::seen::message(store, seen) {
                message.at = Some(crate::workspace_context::now_ms());
                history.push(message);
            }
        }
        stopped
    }

    #[allow(clippy::large_futures, clippy::too_many_lines)]
    pub(super) async fn run_tool(
        &self,
        asked: &ToolCall,
        events: &UnboundedSender<AgentEvent>,
        turn: Option<&crate::edits::Turn>,
    ) -> Message {
        send(
            events,
            AgentEvent::ToolStart {
                id: asked.id.clone(),
                name: asked.name.clone(),
                args: asked.args.clone(),
            },
        );
        self.tools.on_demand().used(&asked.name, &asked.args);
        // The tunable layer's aliases and conversions come first, so that the check, the approval card, the path
        // guards and the tool all see the same arguments.
        let tuned = ToolCall {
            args: self.tools.tuned_arguments(&asked.name, &asked.args),
            ..asked.clone()
        };
        let call = &tuned;
        let mode = self.mode();
        // Judged where the call will run from: a path is read against the folder the agent moved to, as it will be.
        let asked = self.tools.confinement().asked_in(
            self.tools.working_directory().root(),
            &call.name,
            &self
                .tools
                .working_directory()
                .localize(&call.name, &call.args),
        );
        // Not offering a tool is not enough: a model can still ask for one it remembers from earlier in the
        // conversation (or from before the mode changed), so the mode is enforced here too.
        let guarded = matches!(asked, Ok(Some(_)))
            || (self.unattended.is_none()
                && changes_what_runs(call, &self.tools.working_directory().get()));
        // A delegated job runs a closed list without a question. The sandbox, guarded files and the hazard judge ask as
        // ever, and a yes for the whole job never covers those. So its calls are judged before anything else is asked.
        let delegated = self.delegated.load(Ordering::Relaxed);
        let flagged = delegated && self.hazardous(call).await;
        let granted = delegated
            && !self.asks_all.load(Ordering::Relaxed)
            && vivianne_core::delegated::runs_unasked(
                &call.name,
                &call.args,
                self.tools.confinement().is_confined(),
            );
        // Work apart runs by itself, save for what reaches past its folder. Reading elsewhere is not that.
        let apart = self.tools.confinement().is_apart();
        let strays = apart
            && vivianne_core::held::reaches_out(
                &call.name,
                &call.args,
                self.tools.working_directory().root(),
            );
        let leaves =
            matches!(asked, Ok(Some(_))) && !(apart && READS.contains(&call.name.as_str()));
        if guarded || strays || vivianne_core::delegated::asks_every_time(&call.name, &call.args) {
            self.each_time(&call.id);
        }
        // Under a policy of the caller's own: `Some` says it decided, and holds why the call is not run.
        let invalid = self.invalid_arguments(call);
        let gated = match self.gate.as_ref().filter(|_| invalid.is_none()) {
            None => None,
            Some(gate) => Some({
                let judged = match self.caller() {
                    Some(caller) => {
                        crate::orchestration::scope(caller, async { gate.judge(call, mode) }).await
                    }
                    None => gate.judge(call, mode),
                };
                let card = match judged {
                    super::Judged::Run => Ok(None),
                    super::Judged::Refuse(why) => Ok(Some(why)),
                    super::Judged::Ask => Err(super::approval_title(call)),
                    super::Judged::AskAbout(words) => Err(words),
                };
                match card {
                    Ok(said) => said,
                    Err(title) => {
                        self.each_time(&call.id);
                        (!self.approved_as(call, title, events).await)
                            .then(|| "the user did not allow this".to_owned())
                    }
                }
            }),
        };
        let result = if let Some(invalid) = invalid {
            // Before asking the user to approve a call that could not run anyway.
            self.tools.note_call(&call.name, &call.args, true);
            let hint = self
                .tools
                .tuning_hint(&call.name, &call.args)
                .map(|hint| format!(" {hint}"))
                .unwrap_or_default();
            ToolResult {
                content: format!("{invalid}{hint}"),
                is_error: true,
                details: None,
            }
        } else if let Some(Some(why)) = &gated {
            ToolResult {
                content: why.clone(),
                is_error: true,
                details: None,
            }
        } else if gated.is_none() && self.unattended.is_none() && !mode.allows(&call.name) {
            ToolResult {
                content: format!("`{}` is not available in {} mode", call.name, mode.label()),
                is_error: true,
                details: None,
            }
        } else if let Err(why) = &asked {
            ToolResult {
                content: why.clone(),
                is_error: true,
                details: None,
            }
        } else if self.unattended.is_some()
            && (matches!(asked, Ok(Some(_)))
                || changes_what_runs(call, &self.tools.working_directory().get()))
        {
            // What a person would be asked about waits for one.
            if let Some(mut policy) = self.unattended() {
                policy.halt(Verdict::NeedsYou, &call.name, &call.args);
            }
            ToolResult {
                content: NEEDS_YOU.to_owned(),
                is_error: true,
                details: None,
            }
        } else if gated.is_none()
            && self.unattended.is_none()
            && (mode.needs_approval(&call.name) && !runs_without_asking(&call.name) && !granted
            // Leaving the standing sandbox mode is asked for whatever the approval mode is, and so is changing a file
            // that decides what runs next.
            || leaves
                || changes_what_runs(call, &self.tools.working_directory().get())
                || flagged
                || strays
                || !delegated && self.hazardous(call).await)
            && !self.approved(call, events).await
        {
            ToolResult {
                content: "the user did not allow this".to_owned(),
                is_error: true,
                details: None,
            }
        } else {
            if let Some(recorder) = &self.changes {
                // The file is copied before the tool changes it, so both sides of its comparison survive later edits.
                for path in crate::changes::edited_paths(&call.name, &call.args) {
                    recorder.capture(std::path::Path::new(&path)).await;
                }
            }
            // A call that fit its schema and was let through counts toward judging a patch of that tool.
            self.tools.note_call(&call.name, &call.args, false);
            let caller = self.caller();
            let run = async {
                let run = self.tools.execute(&call.name, &call.args);
                match caller {
                    Some(caller) => crate::orchestration::scope(caller, run).await,
                    None => run.await,
                }
            };
            let limit = self.tools.timeout_of(&call.name).or(self.tool_timeout);
            let timed = async {
                match limit {
                    Some(limit) => match tokio::time::timeout(limit, run).await {
                        Ok(done) => done,
                        Err(_) => Some(ToolResult {
                            content: format!(
                                "`{}` did not finish within {} seconds and was stopped",
                                call.name,
                                limit.as_secs().max(1)
                            ),
                            is_error: true,
                            details: None,
                        }),
                    },
                    None => run.await,
                }
            };
            let ran = match turn {
                Some(turn) => {
                    // The arguments as the tool gets them, once the working directory has moved.
                    let args = self
                        .tools
                        .working_directory()
                        .localize(&call.name, &call.args);
                    turn.around(&call.name, &args, timed).await
                }
                None => timed.await,
            };
            let result = ran.unwrap_or_else(|| ToolResult {
                content: unknown_tool(
                    &call.name,
                    self.tool_specs(self.mode()).iter().map(|t| t.name.as_str()),
                ),
                is_error: true,
                details: None,
            });
            match &self.result_filter {
                Some(filter) => (filter.0)(call, result),
                None => result,
            }
        };
        // Nothing a bot reads starts other work.
        if !result.is_error && self.unattended.is_none() {
            let thread = self
                .thread
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(thread) = thread {
                // A pull request this call opened is linked to the thread, and reviewed if the developer asked.
                crate::review::opened_by_tool(
                    &thread,
                    self.tools.working_directory().root().to_path_buf(),
                    self.primary(),
                    call,
                    &result.content,
                );
            }
        }
        let output = if result.is_error {
            format!("error: {}", result.content)
        } else {
            result.content
        };
        send(
            events,
            AgentEvent::ToolEnd {
                id: call.id.clone(),
                name: call.name.clone(),
                output: output.clone(),
                is_error: result.is_error,
                details: result.details,
                args: None,
            },
        );
        Message::tool_result(&call.id, output).failing(result.is_error)
    }

    /// Why a bot's call does not run now, if it does not: its verdict, or a pause or halt since it was judged.
    fn held_back(&self, verdict: Verdict) -> Option<String> {
        let mut policy = self.unattended()?;
        policy.stopped();
        let verdict = match policy.halted() {
            Some(halt) => halt.verdict,
            None => verdict,
        };
        Some(
            match verdict {
                Verdict::Run => return None,
                Verdict::NeedsYou => NEEDS_YOU,
                Verdict::Refused => "this bot does not have that tool",
                Verdict::Paused => "bots are paused",
                Verdict::OutOfSteps => "today's steps are used up",
            }
            .to_owned(),
        )
    }

    /// Answers a call without running it, as a tool row that failed with `why`.
    pub(super) fn refuse_call(
        call: &ToolCall,
        why: &str,
        events: &UnboundedSender<AgentEvent>,
    ) -> Message {
        send(
            events,
            AgentEvent::ToolStart {
                id: call.id.clone(),
                name: call.name.clone(),
                args: call.args.clone(),
            },
        );
        send(
            events,
            AgentEvent::ToolEnd {
                id: call.id.clone(),
                name: call.name.clone(),
                output: why.to_owned(),
                is_error: true,
                details: None,
                args: None,
            },
        );
        Message::tool_result(&call.id, why.to_owned()).failing(true)
    }
}

const NEEDS_YOU: &str = "waiting for the person: the run ends here and nothing in this step ran";

/// What the model is told when it calls a tool that is not in this step's list: the names that look like what it meant.
pub(super) fn unknown_tool<'a>(asked: &str, names: impl Iterator<Item = &'a str>) -> String {
    let asked_lower = asked.to_lowercase();
    let near: Vec<&str> = names
        .filter(|n| {
            let n = n.to_lowercase();
            n.contains(&asked_lower)
                || asked_lower.contains(&n)
                || n.get(..3) == asked_lower.get(..3)
        })
        .take(4)
        .collect();
    if near.is_empty() {
        format!(
            "unknown tool `{asked}`: it is not in this step's tool list. Use only the tools you were given."
        )
    } else {
        format!(
            "unknown tool `{asked}`: it is not in this step's tool list. Did you mean {}?",
            near.join(", ")
        )
    }
}

/// Whether the call changes a file that decides what runs next, or is a command that names one. `folder` is where its
/// paths start.
fn changes_what_runs(call: &ToolCall, folder: &std::path::Path) -> bool {
    use vivianne_core::guarded::{arguments_name_one, command_names_one};
    if matches!(call.name.as_str(), "shell" | "terminal_send") {
        return ["command", "text"]
            .iter()
            .filter_map(|key| call.args[*key].as_str())
            .any(command_names_one);
    }
    !vivianne_core::is_look_only(&call.name) && arguments_name_one(folder, &call.args)
}

/// Whether the user let the desktop or the browser act without asking (their own switches, apart from the mode).
pub(super) fn runs_without_asking(name: &str) -> bool {
    (vivianne_core::is_computer_tool(name) && vivianne_tools::computer::auto())
        || vivianne_tools::browser::auto_approves(name)
}
