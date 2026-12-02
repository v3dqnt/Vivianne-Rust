//! The composer's controls over what the agent may do: file access (the sandbox mode), the plan chip and agent
//! teamwork, with the confirmations the risky ones ask for. What a thread was set to is remembered with it.
//!
//! Port of `ui-permission-presets`, `ui-plan` (the chip) and `ui-agent-team` (the switch).

use std::cell::Cell;
use std::sync::OnceLock;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, PromptLevel, WeakEntity, Window};
use vivianne_core::Mode;
use vivianne_tools::confinement::{self, SandboxMode};

use super::{ChatView, Item, PLACEHOLDER};
use crate::ui_state::ThreadControls;

#[cfg(test)]
mod approve_tests {
    use super::*;

    #[test]
    fn approving_is_offered_only_for_a_finished_plan_and_goes_to_the_mode_before() {
        assert!(approvable(Mode::Plan, false, Some("1. do it")));
        assert!(!approvable(Mode::Plan, true, Some("1. do it")), "still working");
        assert!(!approvable(Mode::Plan, false, None), "nothing was proposed");
        assert!(!approvable(Mode::Plan, false, Some("  ")));
        assert!(!approvable(Mode::Ask, false, Some("a reply")), "only planning has a plan");
        assert_eq!(after_plan(Mode::Auto), Mode::Auto);
        assert_eq!(after_plan(Mode::Plan), Mode::Ask);
    }
}

const PLAN_PLACEHOLDER: &str = "Describe your task to generate a plan";

/// Whether this machine can hold a confined mode, found out once, off the UI thread.
static ENFORCEABLE: OnceLock<bool> = OnceLock::new();

pub struct Controls {
    /// The approval mode the plan chip goes back to.
    pub before_plan: Mode,
    /// The text box shows the plan placeholder.
    plan_hint: Cell<bool>,
}

impl Default for Controls {
    fn default() -> Self {
        std::thread::spawn(|| ENFORCEABLE.get_or_init(confinement::enforceable));
        Self {
            before_plan: Mode::Ask,
            plan_hint: Cell::new(false),
        }
    }
}

/// Full access is the one choice that takes limits away, so it is confirmed.
#[must_use]
pub fn needs_risk_ok(from: SandboxMode, to: SandboxMode) -> bool {
    to == SandboxMode::DangerFullAccess && from != to
}

/// Asks, and runs `then` only if the person picks `yes`.
pub fn confirm<T: 'static>(
    window: &mut Window,
    cx: &mut Context<T>,
    title: &str,
    detail: &str,
    yes: &str,
    then: impl FnOnce(&mut T, &mut Context<T>) + 'static,
) {
    let answer = window.prompt(
        PromptLevel::Warning,
        title,
        Some(detail),
        &[yes, "Cancel"],
        cx,
    );
    cx.spawn(async move |this, cx| {
        if answer.await == Ok(0) {
            this.update(cx, then).ok();
        }
    })
    .detach();
}

impl ChatView {
    /// The thread's file access mode; none for a coding agent, whose tools nothing here holds.
    pub(super) fn sandbox(&self) -> Option<SandboxMode> {
        self.session.as_ref().ok()?.sandbox()
    }

    /// What an agent built to replace this thread's is built with.
    pub(super) fn kept_controls(&self) -> (Option<bool>, Option<confinement::Confinement>) {
        self.session
            .as_ref()
            .ok()
            .map_or((None, None), |s| (s.team_wanted(), Some(s.access())))
    }

    /// What to add when handing a confined thread to a coding agent.
    pub(super) fn unheld_notice(&self) -> String {
        match self.sandbox() {
            Some(mode) if mode != SandboxMode::DangerFullAccess => format!(
                " The {} file access mode does not hold it.",
                confinement::label(mode)
            ),
            _ => String::new(),
        }
    }

    /// Whether the thread's agent has the task board; none for a coding agent.
    pub(super) fn team(&self) -> Option<bool> {
        self.session.as_ref().ok()?.team()
    }

    pub(super) fn pick_sandbox(
        &mut self,
        mode: SandboxMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.sandbox() else {
            self.push_item(
                Item::Notice(
                    "A coding agent runs its own tools: file access modes don't hold it."
                        .to_owned(),
                ),
                cx,
            );
            return;
        };
        if !needs_risk_ok(current, mode) {
            self.apply_sandbox(mode, cx);
            return;
        }
        confirm(
            window,
            cx,
            "Enable Full access?",
            "Commands and edits can then write anywhere you can, outside the project too. Only use it when you trust the current task.",
            "Enable Full access",
            move |chat, cx| chat.apply_sandbox(mode, cx),
        );
    }

    /// Makes this thread no wider than the one that started it: Plan if that one is Plan, and the narrower of the
    /// two file modes. Never widens what it started with.
    pub fn hold_to(&mut self, plan: bool, sandbox: SandboxMode, cx: &mut Context<Self>) {
        if plan {
            self.set_mode(Mode::Plan, cx);
        }
        let now = self.session.as_ref().ok().map(|session| session.access().get());
        if let Some(now) = now {
            let narrower = narrower(now, sandbox);
            if narrower != now {
                self.apply_sandbox(narrower, cx);
            }
        }
    }

    fn apply_sandbox(&mut self, mode: SandboxMode, cx: &mut Context<Self>) {
        if let Ok(session) = self.session.as_mut() {
            session.set_sandbox(mode);
        }
        self.remember_controls();
        cx.notify();
    }

    /// Turns agent teamwork on or off. Off asks first once the model has been asked anything.
    pub(super) fn toggle_team(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(on) = self.team() else {
            return;
        };
        let asked = self
            .session
            .as_ref()
            .is_ok_and(|s| s.history().is_some_and(|h| !h.is_empty()));
        if !(on && asked) {
            self.set_team(!on, cx);
            return;
        }
        confirm(
            window,
            cx,
            "Turn off agent teamwork?",
            "The shared task tools and their instructions stop. Tasks on the board are kept. The model's cache may be lost, which costs more tokens.",
            "Turn off",
            |chat, cx| chat.set_team(false, cx),
        );
    }

    /// A built agent gains no tools, so another is built for the same model. That would end its background jobs, so
    /// it waits for them.
    fn set_team(&mut self, on: bool, cx: &mut Context<Self>) {
        let busy = self.running
            || self
                .session
                .as_ref()
                .ok()
                .and_then(super::session::Session::agent)
                .is_some_and(|agent| agent.background_running());
        let built = if busy {
            Err("wait for the reply and its background jobs to finish".to_owned())
        } else {
            crate::agent_setup::agent_for(
                &self.selection.provider,
                &self.selection.model,
                &self.host.workspace,
                Some(on),
                self.kept_controls().1,
            )
        };
        match built {
            Ok(agent) => {
                let window = self
                    .models
                    .iter()
                    .find(|m| m.provider == self.selection.provider && m.id == self.selection.model)
                    .and_then(|m| m.context_window);
                if let Ok(session) = self.session.as_mut() {
                    session.want_team(on);
                    session.switch_agent(agent, window);
                }
                self.remember_controls();
                self.refresh_context();
                cx.notify();
            }
            Err(why) => self.push_item(
                Item::Notice(format!("Couldn't change agent teamwork: {why}.")),
                cx,
            ),
        }
    }

    /// Saves what the thread is set to, so reopening it does not widen it.
    pub(super) fn remember_controls(&self) {
        if let Ok(session) = &self.session {
            crate::ui_state::save_thread(session.thread_id(), session.controls());
        }
    }

    /// Puts a reopened thread back to what it was set to.
    pub(super) fn restore_controls(&mut self, stored: &ThreadControls, cx: &mut Context<Self>) {
        if let Some(stored) = stored.sandbox.as_deref()
            && let Ok(session) = self.session.as_mut()
        {
            // A name that is no mode means the person meant to restrict.
            session.set_sandbox(confinement::mode_from_setting(Some(stored)).0);
        }
        if let Some(on) = stored.team
            && self.team() == Some(!on)
        {
            self.set_team(on, cx);
        }
    }

    pub(super) fn sync_placeholder(&self, window: &mut Window, cx: &mut Context<Self>) {
        let plan = self.composer.mode == Mode::Plan;
        if self.controls.plan_hint.get() != plan && self.session.is_ok() {
            self.controls.plan_hint.set(plan);
            let text = if plan { PLAN_PLACEHOLDER } else { PLACEHOLDER };
            self.composer
                .input
                .update(cx, |input, cx| input.set_placeholder(text, window, cx));
        }
    }
}

/// What the Approve button sends once plan mode is off.
const APPROVE_MESSAGE: &str = "Go ahead with the plan.";

/// Whether there is a plan to approve: plan mode, nothing running, and a reply to the person's last message.
fn approvable(mode: Mode, running: bool, reply: Option<&str>) -> bool {
    mode == Mode::Plan && !running && reply.is_some_and(|text| !text.trim().is_empty())
}

/// The mode that approving goes to: the one before planning, never Plan itself.
fn after_plan(before: Mode) -> Mode {
    if before == Mode::Plan { Mode::Ask } else { before }
}

/// Shown under a finished plan; a click leaves plan mode and tells the agent to carry it out.
pub fn plan_approve(chat: &ChatView, cx: &mut Context<ChatView>) -> Option<AnyElement> {
    approvable(chat.composer.mode, chat.is_running(), chat.last_reply().as_deref()).then(|| {
        Button::new("plan-approve")
            .primary()
            .xsmall()
            .label("Approve plan")
            .tooltip("Leave plan mode and carry out the plan")
            .on_click(cx.listener(|chat, _e, window, cx| {
                let back = after_plan(chat.controls.before_plan);
                chat.set_mode(back, cx);
                chat.ask(APPROVE_MESSAGE, window, cx);
            }))
            .into_any_element()
    })
}

/// Shown while planning; a click leaves plan mode.
pub fn plan_chip(chat: &ChatView, cx: &mut Context<ChatView>) -> Option<AnyElement> {
    (chat.composer.mode == Mode::Plan).then(|| {
        Button::new("plan-chip")
            .outline()
            .xsmall()
            .label("Plan")
            .icon(IconName::Close)
            .tooltip("Leave plan mode")
            .on_click(cx.listener(|chat, _e, _window, cx| {
                let back = chat.controls.before_plan;
                chat.set_mode(back, cx);
            }))
            .into_any_element()
    })
}

/// What the selector says. File access is named only when something is held back, so a limit is never out of sight.
#[must_use]
pub fn selector_label(mode: Mode, access: Option<SandboxMode>) -> String {
    match access {
        Some(access) if access != SandboxMode::DangerFullAccess => {
            format!("{} · {}", mode.label(), confinement::label(access))
        }
        _ => mode.label().to_owned(),
    }
}

/// The file access choices, added to the selector's menu.
pub fn file_access_items(
    menu: PopupMenu,
    current: SandboxMode,
    me: &WeakEntity<ChatView>,
) -> PopupMenu {
    let enforceable = ENFORCEABLE.get().copied().unwrap_or(true);
    let menu = menu.separator().label("File access");
    SandboxMode::ALL.iter().fold(menu, |menu, &mode| {
        let me = me.clone();
        let refused = mode != SandboxMode::DangerFullAccess && !enforceable;
        let note = if refused {
            " (this machine can't: commands are refused)"
        } else {
            ""
        };
        menu.item(
            PopupMenuItem::new(format!("{}{note}", confinement::label(mode)))
                .checked(mode == current)
                .on_click(move |_event, window, app| {
                    me.update(app, |chat, cx| chat.pick_sandbox(mode, window, cx))
                        .ok();
                }),
        )
    })
}

/// The narrower of two file modes.
fn narrower(a: SandboxMode, b: SandboxMode) -> SandboxMode {
    let rank = |m: SandboxMode| SandboxMode::ALL.iter().position(|x| *x == m).unwrap_or(0);
    if rank(b) < rank(a) { b } else { a }
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;
