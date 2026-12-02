//! The confirmation against a real test window, and what survives a model switch.

use std::sync::Arc;

use gpui::TestAppContext;
use vivianne_runtime::Agent;
use vivianne_tools::Toolbox;
use vivianne_tools::confinement::Confinement;

use super::*;
use crate::chat::session::Session;
use crate::demo::Demo;

struct Count(u32);

impl gpui::Render for Count {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl gpui::IntoElement {
        gpui::div()
    }
}

#[test]
fn a_thread_started_by_another_is_never_wider_than_it() {
    use SandboxMode::{DangerFullAccess as Full, ReadOnly, WorkspaceWrite};
    assert_eq!(narrower(WorkspaceWrite, ReadOnly), ReadOnly);
    assert_eq!(narrower(Full, WorkspaceWrite), WorkspaceWrite);
    assert_eq!(narrower(ReadOnly, Full), ReadOnly);
    assert_eq!(narrower(WorkspaceWrite, Full), WorkspaceWrite);
}

#[test]
fn only_widening_to_full_access_is_confirmed() {
    use SandboxMode::{DangerFullAccess as Full, ReadOnly, WorkspaceWrite};
    assert!(needs_risk_ok(ReadOnly, Full) && needs_risk_ok(WorkspaceWrite, Full));
    assert!(
        !needs_risk_ok(Full, Full)
            && !needs_risk_ok(Full, ReadOnly)
            && !needs_risk_ok(ReadOnly, WorkspaceWrite)
    );
}

#[gpui::test]
fn what_is_confirmed_runs_only_on_yes(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, _cx| Count(0));
    for (answer, expected) in [("Cancel", 0), ("Yes", 1)] {
        cx.update(|window, cx| {
            view.update(cx, |_, cx| {
                confirm(window, cx, "Sure?", "d", "Yes", |count: &mut Count, _| {
                    count.0 += 1;
                })
            });
        });
        assert!(cx.has_pending_prompt());
        cx.simulate_prompt_answer(answer);
        cx.run_until_parked();
        assert_eq!(cx.read(|cx| view.read(cx).0), expected);
    }
}

#[test]
fn a_model_switch_keeps_the_file_access_mode_and_the_wish_for_teamwork() {
    let runtime = Arc::new(tokio::runtime::Runtime::new().expect("a runtime"));
    let folder = std::env::temp_dir();
    let agent = |access: Confinement| {
        let tools = Toolbox::coding_under(&std::env::temp_dir(), access);
        Agent::new(Arc::new(Demo), "m", None, tools)
    };
    let mut session = Session::new(agent(Confinement::default()), runtime, folder);
    // What a subagent started before the switch shares.
    let first = session.agent().expect("our own agent");
    assert_eq!(session.sandbox(), Some(SandboxMode::DangerFullAccess));
    session.want_team(true);
    session.switch_agent(agent(session.access()), None);
    session.set_sandbox(SandboxMode::ReadOnly);
    assert_eq!(
        first.sandbox(),
        SandboxMode::ReadOnly,
        "narrowing reaches it"
    );
    // An agent built apart from the thread is still put in its mode.
    session.switch_agent(agent(Confinement::default()), None);
    assert_eq!(session.sandbox(), Some(SandboxMode::ReadOnly));
    assert_eq!(session.team_wanted(), Some(true));
    assert_eq!(
        session.controls(),
        ThreadControls {
            sandbox: Some("read-only".to_owned()),
            team: Some(true)
        }
    );
}

#[test]
fn the_one_selector_names_file_access_only_when_it_holds_something_back() {
    use vivianne_core::Mode;
    let full = Some(SandboxMode::DangerFullAccess);
    assert_eq!(selector_label(Mode::Ask, full), "Ask for approval");
    assert_eq!(selector_label(Mode::Auto, None), "Auto");
    assert_eq!(
        selector_label(Mode::Ask, Some(SandboxMode::ReadOnly)),
        "Ask for approval · Read Only"
    );
}
