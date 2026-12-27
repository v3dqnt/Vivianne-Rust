//! What the thread may do: its approval mode, its file access mode and agent teamwork. What a thread was set to is
//! remembered with it. The questions asked before a risky choice are the interface's to put.

use serde::Serialize;
use vivianne_core::{APPROVE_PLAN_MESSAGE, Mode, Thinking};
use vivianne_tools::confinement::{self, SandboxMode};

use super::{Chat, ChatUpdate, Message, State};
use crate::chat::items::{Item, NoticeKind};
use crate::chat::setup;
use crate::saved::ui_state::ThreadControls;

/// What the thread is set to, as an interface shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Controls {
    pub mode: Mode,
    /// The file access mode; none for a coding agent, whose tools nothing here holds.
    pub sandbox: Option<String>,
    /// Whether the agent has the task board; none for a coding agent.
    pub team: Option<bool>,
}

/// One thing that can be chosen: the value it is set by, and the words a person reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
    pub hint: String,
    /// This machine cannot hold the limit: commands under it are refused.
    pub refused: bool,
}

/// What a thread's approval mode and file access can be set to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choices {
    pub modes: Vec<Choice>,
    pub access: Vec<Choice>,
}

/// The choices, given whether this machine can hold a confined mode.
#[must_use]
pub fn choices(enforceable: bool) -> Choices {
    let choice = |value: &str, label: &str, hint: &str, refused| Choice {
        value: value.to_owned(),
        label: label.to_owned(),
        hint: hint.to_owned(),
        refused,
    };
    let modes = Mode::ALL
        .into_iter()
        .map(|mode| {
            let value = match mode {
                Mode::Ask => "ask",
                Mode::Auto => "auto",
                Mode::Plan => "plan",
            };
            choice(value, mode.label(), mode.hint(), false)
        })
        .collect();
    let access = SandboxMode::ALL
        .into_iter()
        .map(|mode| {
            let refused = mode != SandboxMode::DangerFullAccess && !enforceable;
            choice(
                mode.as_str(),
                confinement::label(mode),
                confinement::hint(mode),
                refused,
            )
        })
        .collect();
    Choices { modes, access }
}

/// The choices on this machine. Finding out what it can hold may start a process: call it off the interface's thread.
#[must_use]
pub fn choices_here() -> Choices {
    choices(confinement::enforceable())
}

/// Full access is the one choice that takes limits away, so it is confirmed.
#[must_use]
pub fn needs_risk_ok(from: SandboxMode, to: SandboxMode) -> bool {
    to == SandboxMode::DangerFullAccess && from != to
}

/// The mode that approving a plan goes to: the one before planning, never Plan itself.
fn after_plan(before: Mode) -> Mode {
    if before == Mode::Plan {
        Mode::Ask
    } else {
        before
    }
}

/// The narrower of two file modes.
fn narrower(a: SandboxMode, b: SandboxMode) -> SandboxMode {
    let rank = |m: SandboxMode| SandboxMode::ALL.iter().position(|x| *x == m).unwrap_or(0);
    if rank(b) < rank(a) { b } else { a }
}

fn of(state: &State) -> Controls {
    Controls {
        mode: state.mode,
        sandbox: state.session.sandbox().map(|m| m.as_str().to_owned()),
        team: state.session.team(),
    }
}

impl Chat {
    #[must_use]
    pub fn controls(&self) -> Controls {
        of(&self.lock())
    }

    pub(super) fn tell_controls(&self, state: &State) {
        self.tell(ChatUpdate::Controls(of(state)));
    }

    /// What the agent is for from the next message on.
    /// The mode a new thread starts in. Nothing was chosen in it yet, so no box of it is kept for this.
    pub(crate) fn start_in(&self, mode: Mode) {
        let mut state = self.lock();
        state.mode = mode;
        state.session.set_mode(mode);
        self.tell_controls(&state);
    }

    pub fn set_mode(&self, mode: Mode) {
        let mut state = self.lock();
        if mode == Mode::Plan && state.mode != Mode::Plan {
            state.before_plan = state.mode;
            state.planned = false;
        }
        state.mode = mode;
        state.box_.touched = true;
        state.session.set_mode(mode);
        Self::fit_context(&state);
        self.tell_controls(&state);
        self.persist_box(&state);
    }

    /// Whether there is a plan to approve: plan mode, nothing running, and a reply to the last message.
    #[must_use]
    pub fn plan_ready(&self) -> bool {
        let state = self.lock();
        state.mode == Mode::Plan
            && state.planned
            && !state.running
            && crate::chat::items::last_reply(&state.items)
                .is_some_and(|text| !text.trim().is_empty())
    }

    /// Leaves plan mode for the one before it.
    pub fn leave_plan(&self) {
        let back = after_plan(self.lock().before_plan);
        self.set_mode(back);
    }

    /// Approving the plan: plan mode off, then the agent is told to carry it out.
    pub fn approve_plan(self: &std::sync::Arc<Self>, thinking: Thinking) {
        self.leave_plan();
        self.send(Message::words(APPROVE_PLAN_MESSAGE, thinking));
    }

    /// Sets the file access mode. Asking first, where [`needs_risk_ok`] says to, is the caller's.
    pub fn set_sandbox(&self, mode: SandboxMode) {
        let mut state = self.lock();
        if state.session.sandbox().is_none() {
            self.push(
                &mut state,
                Item::Notice(
                    "A coding agent runs its own tools: file access modes don't hold it."
                        .to_owned(),
                ),
            );
            return;
        }
        state.session.set_sandbox(mode);
        Self::remember(&state);
        self.tell_controls(&state);
    }

    /// Sets the file access mode by the name it is stored under.
    ///
    /// # Errors
    /// When no mode has that name.
    pub fn set_sandbox_named(&self, name: &str) -> Result<(), String> {
        let mode = SandboxMode::ALL
            .into_iter()
            .find(|mode| mode.as_str() == name)
            .ok_or_else(|| format!("no such file access mode: {name}"))?;
        self.set_sandbox(mode);
        Ok(())
    }

    /// Makes this thread no wider than the one that started it: Plan if that one is Plan, and the narrower of the
    /// two file modes. Never widens what it started with.
    pub fn hold_to(&self, plan: bool, sandbox: SandboxMode) {
        if plan {
            self.set_mode(Mode::Plan);
        }
        let now = self.lock().session.access().get();
        if narrower(now, sandbox) != now {
            self.set_sandbox(narrower(now, sandbox));
        }
    }

    /// Whether turning teamwork off should be asked about first: it does once the model has been asked anything.
    #[must_use]
    pub fn team_off_needs_ok(&self) -> bool {
        let state = self.lock();
        state.session.team() == Some(true) && state.session.history().is_some_and(|h| !h.is_empty())
    }

    /// Turns agent teamwork on or off. A built agent gains no tools, so another is built for the same model. That
    /// would end its background jobs, so it waits for them.
    pub fn set_team(&self, on: bool) {
        let (selection, access, busy) = {
            let state = self.lock();
            if state.session.team().is_none() {
                return;
            }
            let jobs = state
                .session
                .agent()
                .is_some_and(|agent| agent.background_running());
            (
                state.selection.clone(),
                state.session.access(),
                state.running || jobs,
            )
        };
        let built = if busy {
            Err("wait for the reply and its background jobs to finish".to_owned())
        } else {
            setup::agent_for(
                &selection.provider,
                &selection.model,
                &self.workspace,
                Some(on),
                Some(access),
            )
        };
        let mut state = self.lock();
        match built {
            Ok(agent) => {
                let window = Self::window(&state);
                state.session.want_team(on);
                state.session.switch_agent(agent, window);
                state.routed = None;
                Self::remember(&state);
                self.tell_controls(&state);
            }
            Err(why) => self.push(
                &mut state,
                Item::Alert(
                    NoticeKind::Error,
                    format!("Couldn't change agent teamwork: {why}."),
                ),
            ),
        }
    }

    /// Saves what the thread is set to, so reopening it does not widen it.
    pub(super) fn remember(state: &State) {
        crate::saved::ui_state::save_thread(state.session.thread_id(), state.session.controls());
    }

    /// Puts a reopened thread back to what it was set to.
    pub(super) fn restore_controls(&self, stored: &ThreadControls) {
        if let Some(stored) = stored.sandbox.as_deref() {
            // A name that is no mode means the person meant to restrict.
            self.lock()
                .session
                .set_sandbox(confinement::mode_from_setting(Some(stored)).0);
        }
        let has = self.lock().session.team();
        if let Some(on) = stored.team
            && has == Some(!on)
        {
            self.set_team(on);
        }
        self.tell_controls(&self.lock());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_access_is_asked_about_and_narrowing_is_not() {
        use SandboxMode::{DangerFullAccess as Full, ReadOnly, WorkspaceWrite};
        assert!(needs_risk_ok(ReadOnly, Full) && needs_risk_ok(WorkspaceWrite, Full));
        assert!(
            !needs_risk_ok(Full, Full)
                && !needs_risk_ok(Full, ReadOnly)
                && !needs_risk_ok(ReadOnly, WorkspaceWrite)
        );
        assert_eq!(narrower(Full, ReadOnly), ReadOnly);
        assert_eq!(narrower(ReadOnly, Full), ReadOnly);
    }

    #[test]
    fn approving_a_plan_goes_to_the_mode_before_never_back_to_planning() {
        assert_eq!(after_plan(Mode::Auto), Mode::Auto);
        assert_eq!(after_plan(Mode::Plan), Mode::Ask);
    }
}
