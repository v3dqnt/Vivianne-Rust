//! This conversation's background work and what its newest run changed, with the means to stop a job or a subagent.

use std::sync::Arc;

use vivianne_runtime::Agent;

use super::Chat;
use crate::panels::work::{self, Work};

const NOT_HERE: &str = "A coding agent keeps its own background work.";

impl Chat {
    fn own_agent(&self) -> Option<Arc<Agent>> {
        self.lock().session.agent()
    }

    /// What to draw above the message box. It reads the task board from disk: ask on a timer, not at every frame.
    #[must_use]
    pub fn work(&self) -> Option<Work> {
        let now = self
            .own_agent()
            .map(|agent| agent.activity())
            .unwrap_or_default();
        let state = self.lock();
        work::work(&now, state.changes.as_ref(), state.summary.as_ref())
    }

    /// The end of what a job has printed.
    ///
    /// # Errors
    /// No such job.
    pub fn job_output(&self, id: &str) -> Result<String, String> {
        self.own_agent().ok_or(NOT_HERE)?.job_output(id)
    }

    /// # Errors
    /// No such job, or one that has ended.
    pub fn stop_job(&self, id: &str) -> Result<(), String> {
        self.own_agent().ok_or(NOT_HERE)?.stop_job(id)
    }

    /// # Errors
    /// No such subagent, or one that has finished.
    pub fn stop_subagent(&self, id: &str) -> Result<(), String> {
        self.own_agent().ok_or(NOT_HERE)?.stop_subagent(id)
    }
}
