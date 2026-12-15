use super::*;

impl Agent {
    /// Sends a message into a run that is going: it is added to the conversation before the next model call, and a
    /// run that was about to finish goes on to answer it. Between runs it waits for the next one.
    pub fn steer(&self, text: impl Into<String>) {
        self.inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(text.into());
        self.tools.jobs().steered();
    }

    /// Takes what is waiting to be said (a job that ended while nothing was running), so a surface can start a run
    /// with it. `None` when nothing waits, or after `MAX_WAKES` such runs in a row: the rest waits for the person.
    #[must_use]
    pub fn take_waiting(&self) -> Option<String> {
        if self.wakes.load(Ordering::Relaxed) >= MAX_WAKES {
            return None;
        }
        let waiting: Vec<String> = self
            .inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
            .collect();
        let said = (!waiting.is_empty()).then(|| waiting.join("\n\n"))?;
        self.wakes.fetch_add(1, Ordering::Relaxed);
        self.woke_with
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_from(&said);
        Some(said)
    }

    /// The background jobs started by this agent's tools that have not ended, oldest first.
    #[must_use]
    pub fn background_jobs(&self) -> Vec<vivianne_tools::jobs::JobView> {
        let mut jobs = self.tools.jobs().registry().list(None);
        jobs.retain(|job| !job.status.is_terminal());
        jobs
    }

    /// Whether a background job started by this agent's tools has not ended yet.
    #[must_use]
    pub fn background_running(&self) -> bool {
        !self.background_jobs().is_empty()
    }

    /// Whether a steering message is waiting.
    #[must_use]
    pub fn has_steering(&self) -> bool {
        !self
            .inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }

    pub(super) fn take_steering(&self, history: &mut Vec<Message>) {
        let waiting: Vec<String> = self
            .inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
            .collect();
        for text in waiting {
            history.push(Message::new(Role::User, text).at(crate::workspace_context::now_ms()));
        }
    }
}
