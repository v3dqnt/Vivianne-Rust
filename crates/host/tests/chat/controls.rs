//! What a thread is set to, and which model answers it.

use std::sync::Arc;

use vivianne_core::Mode;
use vivianne_host::chat::controller::{ChatUpdate, Controls};
use vivianne_host::chat::demo::Demo;
use vivianne_host::chat::items::{Item, NoticeKind};
use vivianne_host::chat::models::ModelChoice;
use vivianne_tools::confinement::SandboxMode;

use crate::{finished, in_own_home, text, world};

#[test]
fn a_reopened_thread_gets_its_controls_back() {
    if !in_own_home() {
        return;
    }
    let mut first = world(Arc::new(Demo));
    first.chat.set_sandbox(SandboxMode::ReadOnly);
    first.chat.set_team(false);
    first.chat.set_mode(Mode::Plan);
    first.chat.send(text("hi"));
    finished(&mut first.updates);
    let saved = vivianne_runtime::store::load(&first.chat.thread_id()).expect("saved");
    let set = first.chat.controls();
    drop(first);
    let again = world(Arc::new(Demo));
    again.chat.restore(saved);
    assert_eq!(again.chat.controls(), set);
    assert_eq!(
        set,
        Controls {
            mode: Mode::Plan,
            sandbox: Some("read-only".to_owned()),
            team: Some(false)
        }
    );
}

#[test]
fn another_model_answers_from_then_on_and_one_without_tools_is_warned_about() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Demo));
    let mut plain = ModelChoice::new("demo", "plain", "Plain");
    plain.tools = Some(false);
    w.chat.set_models(vec![plain]);
    w.chat.select_model("demo", "plain");
    assert_eq!(w.chat.model(), ("demo".to_owned(), "plain".to_owned()));
    assert!(
        matches!(w.chat.items().last(), Some(Item::Alert(NoticeKind::Warning, why)) if why.contains("tool calling"))
    );
    w.chat.send(text("hi"));
    finished(&mut w.updates);
    assert_eq!(
        vivianne_runtime::store::load(&w.chat.thread_id())
            .expect("saved")
            .model,
        "plain"
    );
}

#[test]
fn a_model_that_cannot_be_used_leaves_the_thread_on_the_one_it_had() {
    if !in_own_home() {
        return;
    }
    let w = world(Arc::new(Demo));
    w.chat
        .set_models(vec![ModelChoice::new("no-such-provider", "m", "M")]);
    w.chat.select_model("no-such-provider", "m");
    assert_eq!(w.chat.model(), ("demo".to_owned(), "demo".to_owned()));
    assert!(
        matches!(w.chat.items().last(), Some(Item::Alert(NoticeKind::Error, why)) if why.starts_with("Can't use M"))
    );
}

#[test]
fn models_do_not_change_under_a_run() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat
        .set_models(vec![ModelChoice::new("demo", "plain", "Plain")]);
    // A chat names its model as it opens.
    while w.updates.try_recv().is_ok() {}
    w.chat.send(text("hi"));
    w.chat.select_model("demo", "plain");
    assert!(w.chat.items().contains(&Item::Notice(
        "Wait for the reply to finish before switching models.".to_owned()
    )));
    let seen = finished(&mut w.updates);
    assert!(!seen.iter().any(|u| matches!(u, ChatUpdate::Model { .. })));
}

#[test]
fn what_arrives_as_words_is_checked() {
    if !in_own_home() {
        return;
    }
    let w = world(Arc::new(Demo));
    assert_eq!(w.chat.set_sandbox_named("read-only"), Ok(()));
    assert_eq!(
        w.chat.set_sandbox_named("wide-open"),
        Err("no such file access mode: wide-open".to_owned())
    );
    assert_eq!(w.chat.controls().sandbox.as_deref(), Some("read-only"));
    assert!(w.chat.open("no-such-thread").is_err());
}

#[test]
fn what_can_be_chosen_is_listed_in_the_words_a_person_reads_with_what_this_machine_cannot_hold() {
    let held = vivianne_host::chat::controller::choices(true);
    let modes: Vec<(&str, &str)> = held
        .modes
        .iter()
        .map(|c| (c.value.as_str(), c.label.as_str()))
        .collect();
    assert_eq!(
        modes,
        [
            ("ask", "Ask for approval"),
            ("auto", "Auto"),
            ("plan", "Plan")
        ]
    );
    assert_eq!(
        held.modes[1].hint,
        "Acts without asking. Files and commands run as the agent decides."
    );
    let access: Vec<(&str, &str)> = held
        .access
        .iter()
        .map(|c| (c.value.as_str(), c.label.as_str()))
        .collect();
    assert_eq!(
        access,
        [
            ("read-only", "Read Only"),
            ("workspace-write", "Workspace Write"),
            ("danger-full-access", "Full access")
        ]
    );
    assert!(held.access.iter().all(|c| !c.refused));
    let unheld = vivianne_host::chat::controller::choices(false);
    let refused: Vec<bool> = unheld.access.iter().map(|c| c.refused).collect();
    assert_eq!(refused, [true, true, false]);
}

#[test]
fn a_coding_agents_model_menu_names_the_one_in_use_or_says_it_is_the_default() {
    use vivianne_host::chat::controller::agent_menu;
    use vivianne_providers::acp::AgentModel;
    let listed = || {
        vec![
            AgentModel {
                id: "opus".into(),
                name: "Opus".into(),
            },
            AgentModel {
                id: "sonnet".into(),
                name: "Sonnet".into(),
            },
        ]
    };
    let menu = agent_menu(listed(), Some("sonnet".into()));
    assert_eq!(
        (
            menu.label.as_str(),
            menu.current.as_deref(),
            menu.models.len()
        ),
        ("Sonnet", Some("sonnet"), 2)
    );
    // One it no longer lists is still named, and nothing chosen is the agent's default.
    assert_eq!(agent_menu(listed(), Some("haiku".into())).label, "haiku");
    assert_eq!(agent_menu(Vec::new(), None).label, "Default model");
}

#[test]
fn switching_to_plan_after_a_reply_does_not_make_that_reply_the_plan() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat.send(text("find the vulnerabilities"));
    finished(&mut w.updates);
    w.chat.set_mode(Mode::Plan);
    assert!(
        !w.chat.plan_ready(),
        "the answer came before planning began"
    );
    w.chat.send(text("plan how to fix them"));
    finished(&mut w.updates);
    assert!(w.chat.plan_ready(), "a reply made in plan mode is the plan");
    w.chat.set_mode(Mode::Ask);
    w.chat.set_mode(Mode::Plan);
    assert!(!w.chat.plan_ready(), "entering plan mode again starts over");
}

#[test]
fn reopening_a_thread_in_plan_mode_keeps_its_unsent_draft_on_disk() {
    use vivianne_host::saved::composer::{self, Composer};
    if !in_own_home() {
        return;
    }
    let world = world(Arc::new(Demo));
    let id = world.chat.thread_id();
    composer::save(
        &id,
        Composer {
            draft: "half a thought".to_owned(),
            mode: Some(Mode::Plan),
            ..Composer::default()
        },
    );
    let restored = world.chat.restore_composer();
    assert_eq!(restored.draft, "half a thought");
    let on_disk = composer::load(&id).expect("still saved");
    assert_eq!(
        on_disk.draft, "half a thought",
        "setting the mode must not save an empty draft over it"
    );
    assert_eq!(on_disk.mode, Some(Mode::Plan));
}

#[test]
fn with_routing_on_a_message_goes_to_the_model_for_how_hard_it_is() {
    if !in_own_home() {
        return;
    }
    let home = std::path::PathBuf::from(std::env::var_os("VIV_HOME").unwrap());
    let tier = |id: &str| serde_json::json!({"id": id, "api": "demo", "provider": "demo", "contextWindow": 200000});
    std::fs::create_dir_all(home.join("agent")).unwrap();
    std::fs::write(
        home.join("agent").join("settings.json"),
        serde_json::json!({"routing": {"enabled": true, "auto": true, "tiers": {"easy": tier("small"), "hard": tier("big")}}}).to_string(),
    )
    .unwrap();
    let mut world = world(Arc::new(Demo));
    world.chat.send(text("what is in package.json?"));
    finished(&mut world.updates);
    let said: Vec<String> = world
        .chat
        .items()
        .into_iter()
        .filter_map(|item| match item {
            Item::Notice(words) => Some(words),
            _ => None,
        })
        .collect();
    assert!(
        said.iter().any(|s| s == "Easy → small · decided by rules"),
        "{said:?}"
    );
    // Only the turn moved: the composer still shows the person's own pick.
    assert_eq!(world.chat.model(), ("demo".to_owned(), "demo".to_owned()));
}

#[test]
fn a_message_meeting_the_persons_own_condition_goes_to_its_model() {
    if !in_own_home() {
        return;
    }
    let home = std::path::PathBuf::from(std::env::var_os("VIV_HOME").unwrap());
    let model = |id: &str| serde_json::json!({"id": id, "api": "demo", "provider": "demo", "contextWindow": 200000});
    std::fs::create_dir_all(home.join("agent")).unwrap();
    std::fs::write(
        home.join("agent").join("settings.json"),
        serde_json::json!({"routing": {"enabled": true, "auto": true, "tiers": {"easy": model("small")},
            "custom": [{"when": "verification, qa", "model": model("checker")}]}})
        .to_string(),
    )
    .unwrap();
    let mut world = world(Arc::new(Demo));
    world.chat.send(text("run the qa pass on the signup form"));
    finished(&mut world.updates);
    let said: Vec<String> = world
        .chat
        .items()
        .into_iter()
        .filter_map(|item| match item {
            Item::Notice(words) => Some(words),
            _ => None,
        })
        .collect();
    assert!(
        said.iter()
            .any(|s| s == "“verification, qa” → checker · decided by rules"),
        "{said:?}"
    );
}
