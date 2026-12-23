use super::*;

impl Agent {
    /// One model call, on the first target that answers. Each target is retried for passing failures;
    /// a failure that another target could get past moves on, and every move is announced.
    pub(super) async fn stream_step(
        &self,
        history: &[Message],
        events: &UnboundedSender<AgentEvent>,
        thinking: Thinking,
        cancel: &CancellationToken,
    ) -> Result<Step, AgentError> {
        if let Some(advisory) = &self.advisory {
            advisory.see(self.system_prompt(self.mode()), history);
        }
        if let Some(council) = &self.council {
            council.see(self.system_prompt(self.mode()), history);
        }
        let mut last_error: Option<ProviderError> = None;
        // The places to try, in order: the fallbacks to start with, and what a failure's rule says after that.
        let mut queue: std::collections::VecDeque<(Option<usize>, Target)> = self
            .chain
            .order()
            .into_iter()
            .map(|index| (Some(index), self.targets[index].clone()))
            .collect();
        let mut tried: Vec<String> = Vec::new();
        while let Some((index, target)) = queue.pop_front() {
            if let (Some(previous), Some(from)) = (&last_error, tried.last()) {
                send(
                    events,
                    AgentEvent::Fallback {
                        from: from.clone(),
                        to: target.name(),
                        reason: Failure::from(previous).short(),
                    },
                );
            }
            match self
                .open_with_retry(&target, history, thinking, events, cancel)
                .await
            {
                Ok(opened) => {
                    if let Some(index) = index {
                        self.chain.answered(index);
                    }
                    return Ok(collect(opened, events).await?);
                }
                Err(error) => {
                    let failure = Failure::from(&error);
                    tried.push(target.name());
                    last_error = Some(error);
                    match self.where_next(&failure) {
                        Then::Stop => break,
                        Then::Fallbacks => {}
                        Then::Models(models) => {
                            queue = models
                                .into_iter()
                                .filter(|model| !tried.contains(&model.name()))
                                .map(|model| (None, model))
                                .collect();
                        }
                    }
                }
            }
        }
        Err(last_error
            .unwrap_or_else(|| {
                ProviderError::Unavailable("No model is set up to answer.".to_owned())
            })
            .into())
    }

    /// Where a failure that retrying did not get past sends the call. Without rules: the next fallback, unless every
    /// model would fail the same way.
    pub(super) fn where_next(&self, failure: &Failure) -> Then {
        match &self.rules {
            Some(rules) => rules.rule(failure.scenario()).then.clone(),
            None if failure.is_worth_another_target() => Then::Fallbacks,
            None => Then::Stop,
        }
    }

    /// Opens a stream on `target`, retrying passing failures. A failure is only seen as such before
    /// the model has said anything: once text has gone to the user, repeating the call would repeat
    /// that text.
    pub(super) async fn open_with_retry(
        &self,
        target: &Target,
        history: &[Message],
        thinking: Thinking,
        events: &UnboundedSender<AgentEvent>,
        cancel: &CancellationToken,
    ) -> Result<Opened, ProviderError> {
        let projected = match &self.attachments {
            Some(store) => {
                let sees = history.iter().all(|m| m.attachments.is_empty())
                    || self
                        .vision
                        .as_ref()
                        .is_none_or(|v| v.sees(target.provider.id(), &target.model));
                crate::attachments::project(store, history, target.provider.id(), sees, cancel)
                    .await
            }
            None => crate::attachments::Projection {
                messages: history.to_vec(),
                images: Vec::new(),
            },
        };
        let request = self.request(target, &projected.messages, thinking, projected.images);
        let on_retry = |retrying: &crate::resilience::Retrying<'_>| {
            send(
                events,
                AgentEvent::Retrying {
                    attempt: retrying.attempt,
                    max_attempts: retrying.max_attempts,
                    delay: retrying.delay,
                    reason: retrying.reason.short(),
                },
            );
        };
        let attempt = |_| async {
            open(target, &request, events)
                .await
                .map_err(|error| Failure::from(&error))
        };
        let outcome = match &self.rules {
            Some(rules) => {
                let plan = |failure: &Failure| rules.plan(failure.scenario());
                retry_by(crate::resilience::BUDGET, plan, cancel, on_retry, attempt).await
            }
            None => retry(&self.retry, cancel, on_retry, attempt).await,
        };
        match outcome {
            Ok(opened) => Ok(opened),
            Err(Stopped::Failed(failure)) => Err(ProviderError::Failed(failure.message)),
            // The caller's own select ends the step at once; this is only reached if it raced us.
            Err(Stopped::Cancelled) => Err(ProviderError::Failed("cancelled".to_owned())),
        }
    }
}

/// Starts a stream and reads up to its first piece of the answer, so a failure before there is one is
/// seen here, where it can be tried again. Reasoning that comes first is passed on as it arrives.
pub(super) async fn open(
    target: &Target,
    request: &ChatRequest,
    events: &UnboundedSender<AgentEvent>,
) -> Result<Opened, ProviderError> {
    let asked = std::time::Instant::now();
    let mut rest = target.provider.stream(request).await?;
    let first = loop {
        match rest.next().await.transpose()? {
            Some(ChatEvent::Thought(piece)) => send(events, AgentEvent::Thought(piece)),
            other => break other,
        }
    };
    Ok(Opened {
        first,
        rest,
        asked,
        answered: std::time::Instant::now(),
    })
}

/// The advisor's (and the council's) way to a model: one request, no tools, the whole reply as text.
pub(crate) struct ProviderCounsel(pub(crate) Target);

#[async_trait::async_trait]
impl crate::advisor::Counsel for ProviderCounsel {
    async fn answer(
        &self,
        system: Option<String>,
        messages: Vec<Message>,
    ) -> Result<String, String> {
        let request = ChatRequest {
            model: self.0.model.clone(),
            system,
            messages,
            tools: Vec::new(),
            thinking: Thinking::Off,
            images: Vec::new(),
        };
        let (sink, _unread) = tokio::sync::mpsc::unbounded_channel();
        let opened = open(&self.0, &request, &sink)
            .await
            .map_err(|e| e.to_string())?;
        let (text, ..) = collect(opened, &sink).await.map_err(|e| e.to_string())?;
        Ok(text)
    }
}

/// What one model call came to: its text, the tool calls it asked for, what it used, and how long it took.
pub(super) type Step = (String, Vec<ToolCall>, Option<Spent>, Timing);

/// Milliseconds between two moments, saturating.
pub(super) fn millis_between(from: std::time::Instant, to: std::time::Instant) -> u64 {
    u64::try_from(to.saturating_duration_since(from).as_millis()).unwrap_or(u64::MAX)
}

/// Reads a stream to its end, sending text on as it arrives. What the call used is summed, so a stream that
/// reports it in pieces still counts as one call.
pub(super) async fn collect(
    opened: Opened,
    events: &UnboundedSender<AgentEvent>,
) -> Result<Step, ProviderError> {
    let Opened {
        first,
        rest,
        asked,
        answered,
    } = opened;
    let mut stream = futures::stream::iter(first.map(Ok)).chain(rest);
    let (mut text, mut calls, mut spent) = (String::new(), Vec::new(), None::<Spent>);
    while let Some(event) = stream.next().await {
        match event? {
            ChatEvent::Text(piece) => {
                text.push_str(&piece);
                send(events, AgentEvent::Text(piece));
            }
            ChatEvent::Thought(piece) => send(events, AgentEvent::Thought(piece)),
            ChatEvent::ToolCall(call) => calls.push(call),
            ChatEvent::Usage(used) => match spent.as_mut() {
                Some(total) => total.add(&used),
                None => spent = Some(used),
            },
            ChatEvent::Done => break,
        }
    }
    let timing = Timing {
        first_token_ms: millis_between(asked, answered),
        decode_ms: millis_between(answered, std::time::Instant::now()),
        harness: vivianne_lab::harness().version(),
    };
    Ok((text, calls, spent, timing))
}

pub(super) fn usage_event(spent: Spent) -> AgentEvent {
    AgentEvent::Usage {
        provider: spent.provider,
        model: spent.model,
        input: spent.input,
        output: spent.output,
        cache_read: spent.cache_read,
        cache_write: spent.cache_write,
        cost: spent.cost,
    }
}

/// Gives a call an id of its own when the provider sent none, or the same one as an earlier call in the step:
/// results and approvals are matched by id.
pub(super) fn unique_ids(mut calls: Vec<ToolCall>, position: usize) -> Vec<ToolCall> {
    let mut seen = std::collections::HashSet::new();
    for (i, call) in calls.iter_mut().enumerate() {
        if call.id.is_empty() || !seen.insert(call.id.clone()) {
            call.id = format!("call_{position}_{i}");
            seen.insert(call.id.clone());
        }
    }
    calls
}

/// Tells the agent something from its own checks: a reminder in the history, and an event so a surface can show it.
pub(super) fn nudge(
    history: &mut Vec<Message>,
    events: &UnboundedSender<AgentEvent>,
    from: &str,
    text: String,
) {
    send(
        events,
        AgentEvent::Nudge {
            from: from.to_owned(),
            text: text.clone(),
        },
    );
    history.push(
        Message::context(text, vivianne_core::context::ContextSource::Reminder)
            .at(crate::workspace_context::now_ms()),
    );
}

/// A closed channel means nobody is watching; the run still finishes.
pub(super) fn send(events: &UnboundedSender<AgentEvent>, event: AgentEvent) {
    let _ = events.send(event);
}
