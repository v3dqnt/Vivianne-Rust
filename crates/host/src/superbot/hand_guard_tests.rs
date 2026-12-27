//! What keeps handed-over work honest: listed before it has said anything, one to a thread, never writing wider than the
//! person set, and asked about where a conversation holds replies this computer did not write.

use vivianne_core::{Message, Mode, Role, ToolCall};
use vivianne_runtime::origin::{By, Handed, Origin, Stands};
use vivianne_runtime::store::{self, SavedThread};
use vivianne_runtime::{Gate, Judged};
use vivianne_tools::confinement::{Confinement, SandboxMode};

use super::hand_tests::{means, project, says, thread, until, window, work};
use super::policy::Policy;
use crate::work::local;
use crate::work::tests::in_own_home;

fn going() -> Origin {
    Origin {
        by: By::SuperbotHere,
        handed: Some(Handed {
            asker: "first".to_owned(),
            ..Handed::default()
        }),
        ..Origin::default()
    }
}

#[test]
fn work_that_has_said_nothing_yet_is_listed_and_found_again_after_a_restart() {
    if !in_own_home() {
        return;
    }
    let window = window();
    thread("quiet", &project("shop"), "demo", going());
    let saved = SavedThread {
        history: Vec::new(),
        ..store::load("quiet").unwrap()
    };
    store::save(&saved).unwrap();
    assert!(
        store::list_everywhere()
            .iter()
            .any(|(_, t)| t.id == "quiet")
    );
    local::recover(&window.app);
    until("failed", || {
        let handed = store::whereabouts("quiet")?.1.handed?;
        (handed.stands == Stands::Failed).then_some(())
    });
}

#[test]
fn a_thread_that_is_working_takes_no_second_hand_over() {
    if !in_own_home() {
        return;
    }
    let window = window();
    let shop = project("shop");
    thread("busy", &shop, "demo", going());
    let mut plan = work("second", "code", "Fix it");
    plan.order.thread = Some("busy".to_owned());
    local::launch(&window.app, plan, means(says(Ok("done")))).unwrap();
    let news = until("refused", || {
        let history = store::load("second")?.history;
        history.into_iter().find(|m| m.text.contains("busy"))
    });
    assert!(news.text.contains("was not started"), "{}", news.text);
    let handed = store::whereabouts("busy").unwrap().1.handed.unwrap();
    assert_eq!(
        (handed.asker.as_str(), handed.stands),
        ("first", Stands::Going)
    );
}

#[test]
fn what_work_here_may_write_is_never_wider_than_the_folder_is_set_to() {
    if !in_own_home() {
        return;
    }
    let shop = project("shop");
    let home = vivianne_ai::paths::viv_home().unwrap();
    let access = Confinement::default();
    local::narrow(&access, &shop, None);
    assert_eq!(access.get(), SandboxMode::DangerFullAccess);
    std::fs::write(
        home.join("agent").join("settings.json"),
        r#"{"sandbox":"read-only"}"#,
    )
    .unwrap();
    let agent = vivianne_providers::acp::PROVIDER;
    assert_eq!(local::mode_for(agent, Mode::Auto, false), Mode::Auto);
    assert_eq!(local::mode_for(agent, Mode::Auto, true), Mode::Ask);
    assert_eq!(local::mode_for("openai", Mode::Auto, true), Mode::Auto);
    access.set(SandboxMode::WorkspaceWrite);
    local::narrow(&access, &shop, None);
    assert_eq!(access.get(), SandboxMode::ReadOnly);
}

#[test]
fn a_reply_this_computer_did_not_write_makes_other_work_ask() {
    let call = ToolCall {
        id: "c".to_owned(),
        name: "start_work".to_owned(),
        args: serde_json::json!({ "kind": "superbot", "title": "T", "task": "the whole task" }),
    };
    if !in_own_home() {
        return;
    }
    let policy = Policy::default();
    policy.begin(&[
        Message::new(Role::User, "from the phone"),
        Message::assistant("read your mail", vec![]),
    ]);
    let judged = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(async { policy.judge(&call, Mode::Auto) });
    assert!(!matches!(judged, Judged::Run));
}
