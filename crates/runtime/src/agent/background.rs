use super::*;

impl Agent {
    /// Condenses the older part of the conversation into one summary when it fills the window (or, with `force`,
    /// because the provider said it does not fit). `true` if it did. The newest part stays word for word.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub(super) async fn make_room(
        &self,
        history: &mut Vec<Message>,
        events: &UnboundedSender<AgentEvent>,
        force: bool,
    ) -> bool {
        let reported = self.window.load(Ordering::Relaxed);
        let window = compact::effective_window(reported);
        // What a request carries: the conversation, and the instructions and tool definitions that ride along with it.
        let total = self.breakdown(history).total();
        // When to condense, and how much stays word for word.
        let numbers = vivianne_lab::harness().compaction;
        if !force && (total as f32) < window as f32 * numbers.threshold {
            return false;
        }
        // A provider that said the request did not fit, with no window reported, shows the real one is under the
        // default: keep a share of what is there, not of a window it does not have.
        let basis = if reported == 0 && force {
            total.min(window)
        } else {
            window
        };
        let cut = history::pick_cut(
            history,
            (basis as f32 * numbers.keep) as u32,
            numbers.min_messages,
        );
        if cut == 0 {
            return false;
        }
        let failed_at = self.summary_failed_at.load(Ordering::Relaxed);
        if !force && failed_at > 0 && history.len() < failed_at + RETRY_SUMMARY_AFTER {
            return false;
        }
        let summary = self.summarise(&history[..cut], events).await;
        let Some(summary) =
            summary.filter(|s| compact::shrinks(s, compact::tokens_of(&history[..cut])))
        else {
            self.summary_failed_at
                .store(history.len().max(1), Ordering::Relaxed);
            return false;
        };
        self.summary_failed_at.store(0, Ordering::Relaxed);
        if let Some(condensed) = &self.condensed {
            condensed.tell(&history[..cut], &summary);
        }
        compact::replace_head(history, cut, &summary);
        send(
            events,
            AgentEvent::Compacted {
                before: total,
                after: self.breakdown(history).total(),
            },
        );
        true
    }

    /// Asks the first model for a checkpoint of `part`: once with more of each tool result, once with less (a
    /// call that failed on size gets a second go). `None` if neither gives one.
    pub(super) async fn summarise(
        &self,
        part: &[Message],
        events: &UnboundedSender<AgentEvent>,
    ) -> Option<String> {
        for target in &self.background_targets() {
            for preview in compact::PREVIEW_CHARS {
                let request = ChatRequest {
                    model: target.model.clone(),
                    system: Some(compact::INSTRUCTION.to_owned()),
                    messages: vec![Message::new(
                        Role::User,
                        compact::render_transcript(part, preview),
                    )],
                    tools: Vec::new(),
                    thinking: Thinking::Off,
                    images: Vec::new(),
                };
                // What the summariser says is not part of the conversation, so its text goes nowhere.
                let (sink, _unread) = tokio::sync::mpsc::unbounded_channel();
                let asked = async { collect(open(target, &request, &sink).await?, &sink).await };
                if let Ok(Ok((text, _, spent, _))) =
                    tokio::time::timeout(SUMMARY_TIMEOUT, asked).await
                {
                    if let Some(spent) = spent {
                        send(events, usage_event(spent));
                    }
                    if !text.trim().is_empty() {
                        return Some(text);
                    }
                }
            }
        }
        None
    }

    /// The keeper's look at `history`: has the run drifted from what the person asked? Only the helper model is asked,
    /// so a run with no helper is never watched for drift. `Some(why)` on a drift.
    pub(super) async fn keeper_look(&self, history: &[Message]) -> Option<String> {
        use crate::watch::keeper;
        let target = self
            .helper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        let request = keeper::request(history)?;
        let ask = ChatRequest {
            model: target.model.clone(),
            system: Some(keeper::INSTRUCTION.to_owned()),
            messages: vec![Message::new(Role::User, keeper::prompt(request, history))],
            tools: Vec::new(),
            thinking: Thinking::Off,
            images: Vec::new(),
        };
        let (sink, _unread) = tokio::sync::mpsc::unbounded_channel();
        let asked = async { collect(open(&target, &ask, &sink).await?, &sink).await };
        let Ok(Ok((text, ..))) = tokio::time::timeout(TITLE_TIMEOUT, asked).await else {
            return None;
        };
        let (drifting, why) = keeper::parse(&text)?;
        let verdict = crate::watch::judge::Verdict {
            yes: drifting,
            confidence: 1.0,
            by: "helper",
        };
        crate::watch::ledger::keep("drift", &why, verdict, drifting);
        drifting.then_some(why)
    }

    /// A short title for a conversation that opens with `first_ask`, from the first model. `None` if it does not
    /// answer in time or does not answer with a title; the caller keeps its own cleaned-up sentence then.
    #[allow(clippy::collapsible_if)]
    pub async fn title(&self, first_ask: &str) -> Option<String> {
        let (system, user) = crate::title::title_prompt(first_ask);
        for target in &self.background_targets() {
            let request = ChatRequest {
                model: target.model.clone(),
                system: Some(system.clone()),
                messages: vec![Message::new(Role::User, user.clone())],
                tools: Vec::new(),
                thinking: Thinking::Off,
                images: Vec::new(),
            };
            let (sink, _unread) = tokio::sync::mpsc::unbounded_channel();
            let asked = async { collect(open(target, &request, &sink).await?, &sink).await };
            if let Ok(Ok((text, ..))) = tokio::time::timeout(TITLE_TIMEOUT, asked).await {
                if let Some(title) = crate::title::parse_title(&text) {
                    return Some(title);
                }
            }
        }
        None
    }
}
