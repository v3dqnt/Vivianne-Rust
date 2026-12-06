//! What starts a run besides the message box: an automation's steps, a resumed task, a background job.

use std::sync::Arc;
use std::time::{Duration, Instant};

use vivianne_core::Thinking;
use vivianne_host::chat::controller::ChatUpdate;
use vivianne_host::chat::demo::Demo;
use vivianne_host::chat::items::Item;
use vivianne_host::chat::session::RESUME_PROMPT;
use vivianne_runtime::automation::Step;

use crate::run::Panics;
use crate::{World, finished, in_own_home, text, world};

fn step(prompt: &str, ask_first: bool) -> Step {
    Step {
        prompt: prompt.to_owned(),
        ask_first,
    }
}

fn next(w: &mut World, wanted: impl Fn(&ChatUpdate) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match w.updates.try_recv() {
            Ok(update) if wanted(&update) => return,
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
        assert!(
            Instant::now() < deadline,
            "it never came: {:?}",
            w.chat.items()
        );
    }
}

fn user(items: &[Item], words: &str) -> bool {
    items.contains(&Item::User(words.to_owned()))
}

#[test]
fn a_workflows_steps_follow_each_reply_and_one_that_asks_first_waits_in_the_box() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat.run_automation(
        "Nightly",
        "first",
        vec![step("second", false), step("third", true)],
        Thinking::Off,
    );
    finished(&mut w.updates);
    finished(&mut w.updates);
    next(&mut w, |u| *u == ChatUpdate::Draft("third".to_owned()));
    let items = w.chat.items();
    assert!(user(&items, "first") && user(&items, "second") && !user(&items, "third"));
    assert!(matches!(items.last(), Some(Item::Notice(said)) if said.contains("waits for your OK")));
    assert_eq!(
        vivianne_runtime::store::load(&w.chat.thread_id())
            .expect("saved")
            .title,
        "Nightly"
    );
}

#[test]
fn a_workflow_does_not_go_on_after_a_step_that_failed() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Panics));
    w.chat.run_automation(
        "Nightly",
        "first",
        vec![step("second", false)],
        Thinking::Off,
    );
    finished(&mut w.updates);
    std::thread::sleep(Duration::from_millis(500));
    assert!(!user(&w.chat.items(), "second"));
}

#[test]
fn a_stopped_workflow_stays_stopped() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat.run_automation(
        "Nightly",
        "first",
        vec![step("second", false)],
        Thinking::Off,
    );
    w.chat.cancel();
    finished(&mut w.updates);
    w.chat.send(text("hi"));
    finished(&mut w.updates);
    std::thread::sleep(Duration::from_millis(500));
    assert!(!user(&w.chat.items(), "second"));
}

#[test]
fn an_interrupted_task_is_offered_with_the_message_that_resumes_it() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat.offer_resume();
    next(&mut w, |u| {
        *u == ChatUpdate::Draft(RESUME_PROMPT.to_owned())
    });
}

#[test]
fn what_a_job_has_to_say_to_an_idle_thread_starts_a_run() {
    if !in_own_home() {
        return;
    }
    let mut w = world(Arc::new(Demo));
    w.chat
        .agent()
        .expect("own agent")
        .steer("The build finished.");
    w.chat.watch_jobs();
    finished(&mut w.updates);
    assert_eq!(
        w.chat.items()[0],
        Item::Notice("The build finished.".to_owned())
    );
}
