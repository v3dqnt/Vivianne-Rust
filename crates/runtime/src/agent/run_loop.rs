use super::*;

impl Agent {
    pub(super) fn mode(&self) -> Mode {
        *self.mode.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Run until the model stops asking for tools. New messages are appended to
    /// `history`. Dropping the returned future cancels the run.
    pub async fn run(
        &self,
        history: &mut Vec<Message>,
        events: &UnboundedSender<AgentEvent>,
        thinking: Thinking,
    ) -> Result<(), AgentError> {
        self.run_until(history, events, thinking, &CancellationToken::new())
            .await
    }

    /// [`run`](Self::run) that also stops when `cancel` is triggered. A stopped run leaves `history`
    /// consistent: every tool call the model made has an answer.
    pub async fn run_until(
        &self,
        history: &mut Vec<Message>,
        events: &UnboundedSender<AgentEvent>,
        thinking: Thinking,
        cancel: &CancellationToken,
    ) -> Result<(), AgentError> {
        if let Some(broker) = &self.questions {
            // Weak, so the agent's broker does not keep the run's channel open after the run has ended.
            let events = events.downgrade();
            broker.attach(Some(std::sync::Arc::new(move |pending| {
                if let Some(events) = events.upgrade() {
                    send(
                        &events,
                        AgentEvent::Question {
                            id: pending.id,
                            questions: pending.questions,
                        },
                    );
                }
            })));
        }
        if let Some(gate) = &self.gate {
            gate.begin(history);
        }
        // A run the person started gives the jobs their wakes back.
        let asked = history.iter().rev().find(|m| m.role == Role::User);
        let woke = self
            .woke_with
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if asked.is_some_and(|m| m.text != woke) {
            self.wakes.store(0, Ordering::Relaxed);
        }
        if let Some(recorder) = &self.changes {
            recorder
                .start(vivianne_context::time::turn_of(history))
                .await;
        }
        let turn = match &self.edits {
            Some(edits) => {
                let thread = self
                    .thread
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                Some(edits.turn(thread, history).await)
            }
            None => None,
        };
        // A turn the person stops, by the token or by dropping this future, takes its subagents with it.
        let mut subagents = StopsSubagents(self.caller().map(|c| c.thread));
        let outcome = self
            .run_loop(history, events, thinking, cancel, turn.as_ref())
            .await;
        if !cancel.is_cancelled() {
            subagents.0 = None;
        }
        if let Some(recorder) = &self.changes {
            // However the run ended, what it changed so far is recorded.
            let _ = recorder.finish().await;
        }
        if let Some(turn) = &turn {
            turn.finish().await;
        }
        outcome
    }

    #[allow(clippy::collapsible_if, clippy::too_many_lines)]
    pub(super) async fn run_loop(
        &self,
        history: &mut Vec<Message>,
        events: &UnboundedSender<AgentEvent>,
        thinking: Thinking,
        cancel: &CancellationToken,
        turn: Option<&crate::edits::Turn>,
    ) -> Result<(), AgentError> {
        // The connected MCP servers' tools, read again if a server changed its list.
        self.tools.refresh().await;
        if let Some(source) = &self.context_source {
            let standing = (source.0)().await;
            *self.context.lock().unwrap_or_else(PoisonError::into_inner) = standing;
        }
        let mut attempts = Attempts::default();
        let mut repeats = Repeats::default();
        let mut writes = crate::write_cap::Writes::default();
        let mut condensed_for_overflow = false;
        // The watch: unchecked edits, claims a failed check contradicts, weakened tests, a step failing again and again.
        let mut watch = crate::watch::Watch::new();
        // How often the keeper said the run drifted.
        let mut drifts = 0;
        // The profiler: what kind of request this is, the tools it needs, and the guidance that fits it.
        let library = crate::profiler::library::shared();
        let mut profiled = None;
        if crate::profiler::on() && self.unattended.is_none() {
            if let Some(request) = crate::profiler::request(history).map(str::to_owned) {
                let profile = crate::profiler::classify(&request).await;
                *self.profile.lock().unwrap_or_else(PoisonError::into_inner) = Some(profile);
                let tools = self
                    .tool_specs(self.mode())
                    .into_iter()
                    .map(|d| d.name)
                    .collect();
                let mut run = crate::profiler::Run::new(profile, &request, tools);
                run.linter = self
                    .workspace
                    .as_ref()
                    .is_some_and(|w| crate::profiler::has_linter(w.cwd()));
                if let Some(text) = run.guidance(&library, crate::profiler::Moment::Start, "", 0) {
                    nudge(history, events, "profiler", text);
                }
                profiled = Some(run);
            }
        } else {
            *self.profile.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
        // Whether the plan went through `present_plan`, and whether the model was already told it must.
        let (mut presented, mut told_to_present) = (false, false);
        // Where the conversation had moved its working directory, read back from what it did (also after a resume).
        self.tools
            .working_directory()
            .replay(&crate::history::calls_with_outcomes(history));
        for call in history.iter().flat_map(|m| &m.tool_calls) {
            self.tools.on_demand().used(&call.name, &call.args);
        }
        // Paths the tools used since the last model call: a folder they reach may hold instructions of its own.
        let mut touched: Vec<String> = Vec::new();
        for step in 1..=self.max_steps {
            // A run that was cut off earlier may have left calls without results, which a provider refuses.
            history::repair(history);
            // A bot's model requests are counted, and a paused or halted one makes none.
            if self.unattended().is_some_and(|mut p| !p.take_step()) {
                send(events, AgentEvent::Done);
                return Ok(());
            }
            if self.has_steering() {
                repeats.reset();
            }
            self.take_steering(history);
            if step + STEP_WARNING == self.max_steps && self.max_steps > 2 * STEP_WARNING {
                history.push(
                    Message::new(
                        Role::User,
                        format!("[Only {STEP_WARNING} steps remain in this run. Finish the task now, or say plainly what is done and what is left.]"),
                    )
                    .at(crate::workspace_context::now_ms()),
                );
            }
            let (provider, model) = self.primary();
            self.tools
                .set_step(vivianne_tools::StepInfo { provider, model });
            let made_room = tokio::select! {
                () = cancel.cancelled() => None,
                made = self.make_room(history, events, false) => Some(made),
            };
            if made_room.is_none() {
                send(events, AgentEvent::Stopped);
                return Ok(());
            }
            history::mask_old_results(history);
            // A repository's instruction files are not instructions to a bot.
            if let (Some(workspace), None) = (&self.workspace, &self.unattended) {
                workspace.prepare(history, step, &touched);
            }
            touched.clear();
            // Everything so far (the person's message, the last results) is durable before the model is asked.
            self.save_now(history)?;
            let streamed = tokio::select! {
                () = cancel.cancelled() => None,
                streamed = self.stream_step(history, events, thinking, cancel) => Some(streamed),
            };
            let Some(streamed) = streamed else {
                send(events, AgentEvent::Stopped);
                return Ok(());
            };
            let (text, calls, spent, timing) = match streamed {
                Ok(step) => {
                    condensed_for_overflow = false;
                    step
                }
                // The request was too big for the window: condense the conversation and ask again, once.
                Err(AgentError::Provider(error))
                    if !condensed_for_overflow
                        && Failure::from(&error).is_context_overflow()
                        && self.make_room(history, events, true).await =>
                {
                    condensed_for_overflow = true;
                    continue;
                }
                // Stopped, and the stream noticed before the select above did: that is a stop, not a failure.
                Err(_) if cancel.is_cancelled() => {
                    send(events, AgentEvent::Stopped);
                    return Ok(());
                }
                Err(error) => return Err(error),
            };
            if let Some(spent) = spent {
                send(events, usage_event(spent));
            }
            let finished = calls.is_empty();
            let calls = unique_ids(calls, history.len());
            history.push(
                Message::assistant(text, calls.clone())
                    .at(crate::workspace_context::now_ms())
                    .timed(timing),
            );
            if finished {
                // Something said while the model was answering still gets its answer.
                if self.has_steering() {
                    continue;
                }
                // Work changed and never checked, or a claim the last check contradicts, is not finished until it is said so.
                let reply = history.last().map(|m| m.text.clone()).unwrap_or_default();
                if let Some(said) = watch.at_finish(&reply, profiled.is_some()).await {
                    nudge(history, events, "watch", said.text);
                    continue;
                }
                if let Some(run) = profiled.as_mut().filter(|run| !run.spent()) {
                    // Whether the reply claims the work is done is a quality check's fact, asked only when there was work.
                    run.claimed = run.worked() && crate::watch::claimed(&reply).await;
                    if let Some(text) =
                        run.guidance(&library, crate::profiler::Moment::Finish, &reply, 0)
                    {
                        nudge(history, events, "quality", text);
                        continue;
                    }
                }
                // With an advisor on, a plan is shown only through present_plan: once per run, it is told so.
                if self.advisory.is_some()
                    && self.mode() == Mode::Plan
                    && !presented
                    && !told_to_present
                    && history.last().is_some_and(|m| !m.text.trim().is_empty())
                {
                    told_to_present = true;
                    history.push(
                        Message::context(
                            "[You are in Plan mode with an advisor on. Present the plan by calling present_plan with it, so it is reviewed and shown to the person as a plan. Do not only write it in a reply.]",
                            vivianne_core::context::ContextSource::Reminder,
                        )
                        .at(crate::workspace_context::now_ms()),
                    );
                    continue;
                }
                send(events, AgentEvent::Done);
                return Ok(());
            }
            presented |= calls.iter().any(|c| c.name == "present_plan");
            // What the model asked for is durable before any of it happens.
            self.save_now(history)?;
            touched.extend(calls.iter().flat_map(|c| touched_paths(&c.args)));
            watch.saw_calls(&calls);
            let before = history.len();
            let stopped = self
                .run_tools(
                    &calls,
                    history,
                    events,
                    cancel,
                    (&mut attempts, &mut repeats, &mut writes, turn),
                )
                .await;
            if stopped {
                // Nobody will answer what was still being asked.
                self.asking
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clear();
                send(events, AgentEvent::Stopped);
                return Ok(());
            }
            if self.bot_stopped() {
                send(events, AgentEvent::Done);
                return Ok(());
            }
            watch.saw_results(&calls, &history[before.min(history.len())..]);
            if let Some(run) = profiled.as_mut() {
                run.saw(&calls, &history[before.min(history.len())..]);
                for moment in [
                    crate::profiler::Moment::Commit,
                    crate::profiler::Moment::Fail,
                    crate::profiler::Moment::Edit,
                ] {
                    if let Some(text) = run.guidance(&library, moment, "", calls.len()) {
                        nudge(history, events, "quality", text);
                        break;
                    }
                }
            }
            if crate::watch::on()
                && self.unattended.is_none()
                && step % crate::watch::keeper::EVERY == 0
                && drifts < crate::watch::keeper::MOST
            {
                if let Some(why) = self.keeper_look(history).await {
                    drifts += 1;
                    nudge(history, events, "keeper", crate::watch::keeper::nudge(&why));
                }
            }
            if let Some(said) = watch.between_steps() {
                nudge(history, events, "watch", said.text);
            }
        }
        send(events, AgentEvent::StepLimit);
        Ok(())
    }
}
