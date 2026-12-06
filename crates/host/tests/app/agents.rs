use std::time::Duration;

use vivianne_core::{Mode, Thinking};
use vivianne_host::chat::controller::Message;
use vivianne_runtime::orchestration::{Delivered, Held, ThreadHub};
use vivianne_tools::confinement::SandboxMode;

use crate::{in_own_home, opened, say, shown, told, until, world};

#[test]
fn a_question_to_a_saved_thread_opens_it_and_returns_its_reply() {
    if !in_own_home() {
        return;
    }
    let mut world = world();
    let chat = world.app.new_thread().unwrap();
    say(&chat, "first");
    let id = chat.thread_id();
    world.app.close(&id);
    let threads = world.app.threads_for_agents();
    let reply = world
        .runtime
        .block_on(threads.ask(&id, "what now?".to_owned(), Duration::from_secs(60)))
        .unwrap();
    assert!(!reply.trim().is_empty());
    assert!(!reply.starts_with("(it finished"), "{reply}");
    // A saved thread another one writes to is opened in front of the person.
    assert_eq!(shown(&told(&mut world.updates)), [id]);
    assert!(
        world
            .runtime
            .block_on(threads.deliver("nothing", "x".to_owned()))
            .is_err()
    );
}

#[test]
fn a_busy_thread_is_given_the_message_after_its_turn_not_during_it() {
    if !in_own_home() {
        return;
    }
    let world = world();
    let chat = world.app.new_thread().unwrap();
    let threads = world.app.threads_for_agents();
    chat.send(Message::words("start", Thinking::default()));
    assert!(chat.is_running());
    assert!(
        chat.send_when_idle(Message::words("not now", Thinking::default()))
            .is_none()
    );
    let said = world
        .runtime
        .block_on(threads.deliver(&chat.thread_id(), "from another".to_owned()));
    assert_eq!(said, Ok(Delivered::Queued));
    until("the queued message is sent", || {
        !chat.is_running() && format!("{:?}", chat.items()).contains("from another")
    });
}

#[test]
fn a_thread_a_thread_starts_is_held_to_it_and_named() {
    if !in_own_home() {
        return;
    }
    let mut world = world();
    let threads = world.app.threads_for_agents();
    let held = Held {
        mode: Mode::Plan,
        sandbox: SandboxMode::ReadOnly,
    };
    let made = world
        .runtime
        .block_on(threads.spawn(
            Some("Side job".to_owned()),
            "look around".to_owned(),
            None,
            held,
        ))
        .unwrap();
    assert_eq!(made.title, "Side job");
    let chat = world.app.thread(&made.id).unwrap();
    assert_eq!(chat.title(), "Side job");
    assert_eq!(chat.controls().mode, Mode::Plan);
    assert_eq!(
        chat.controls().sandbox.as_deref(),
        Some(SandboxMode::ReadOnly.as_str())
    );
    assert_eq!(opened(&mut world.updates), [made.id]);
    let refused = world.runtime.block_on(threads.spawn(
        None,
        "do".to_owned(),
        Some("claude".to_owned()),
        held,
    ));
    assert!(refused.is_err_and(|why| why.contains("not available yet")));
    until("the new thread finishes", || !chat.is_running());
}
