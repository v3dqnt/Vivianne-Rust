use vivianne_runtime::automation;
use vivianne_runtime::schedule::board;
use vivianne_runtime::schedule::domain::{CreateSpec, Target, Task, Timing};
use vivianne_runtime::schedule::store::Store;

use crate::{in_own_home, opened, say, until, world};

fn task(id: &str, target: Target) -> Task {
    Task {
        id: id.to_owned(),
        title: "Morning check".to_owned(),
        prompt: "check the build".to_owned(),
        timing: Timing::Every {
            every_seconds: 3600,
        },
        scheduled_at: 4_000_000_000_000,
        target,
        active: true,
        created_at: 0,
        updated_at: 0,
    }
}

#[test]
fn an_automation_runs_in_a_new_thread_under_its_name() {
    if !in_own_home() {
        return;
    }
    let mut world = world();
    let made = automation::create(automation::New {
        name: "Nightly".to_owned(),
        prompt: "tidy up".to_owned(),
        cron: "0 3 * * *".to_owned(),
        ..automation::New::default()
    })
    .unwrap();
    world
        .app
        .run_automation(automation::run_now(&made.id).unwrap());
    let ids = opened(&mut world.updates);
    assert_eq!(ids.len(), 1);
    let chat = world.app.thread(&ids[0]).unwrap();
    assert_eq!(chat.title(), "Nightly");
    assert!(format!("{:?}", chat.items()).contains("tidy up"));
    until("it finishes", || !chat.is_running());
}

#[test]
fn a_task_asked_to_run_now_is_sent_once_and_the_next_run_stays() {
    if !in_own_home() {
        return;
    }
    let mut world = world();
    let store = Store::standard();
    store
        .add(task(
            "t1",
            Target::New {
                create: CreateSpec::default(),
            },
        ))
        .unwrap();
    board::ask_to_run("t1");
    world.app.run_queued();
    assert!(!board::is_queued("t1"));
    let ids = opened(&mut world.updates);
    assert_eq!(ids.len(), 1);
    let chat = world.app.thread(&ids[0]).unwrap();
    assert_eq!(chat.title(), "Morning check");
    assert!(format!("{:?}", chat.items()).contains("check the build"));
    let entry = store.view("t1").unwrap();
    assert_eq!(entry.deliveries.len(), 1);
    assert_eq!(entry.deliveries[0].session_id, ids[0]);
    assert_eq!(entry.task.scheduled_at, 4_000_000_000_000);

    // A task for a busy conversation waits.
    store
        .add(task(
            "t2",
            Target::Session {
                session_id: ids[0].clone(),
            },
        ))
        .unwrap();
    until("the first run ends", || !chat.is_running());
    chat.send(vivianne_host::chat::controller::Message::words(
        "busy",
        vivianne_core::Thinking::default(),
    ));
    board::ask_to_run("t2");
    world.app.run_queued();
    assert!(board::is_queued("t2"));
    until("the turn ends", || !chat.is_running());
    world.app.run_queued();
    assert!(!board::is_queued("t2"));
    assert!(
        opened(&mut world.updates).is_empty(),
        "it went to the open thread"
    );

    // A deleted one just leaves the queue.
    board::ask_to_run("gone");
    world.app.run_queued();
    assert!(!board::is_queued("gone"));
    until("it finishes", || !chat.is_running());
}

#[test]
fn a_task_for_a_saved_thread_that_is_closed_goes_to_that_thread() {
    if !in_own_home() {
        return;
    }
    let mut world = world();
    let chat = world.app.new_thread().unwrap();
    let id = chat.thread_id();
    say(&chat, "hello there");
    assert!(world.app.close(&id));
    opened(&mut world.updates);

    let store = Store::standard();
    store
        .add(task(
            "t1",
            Target::Session {
                session_id: id.clone(),
            },
        ))
        .unwrap();
    board::ask_to_run("t1");
    world.app.run_queued();
    let entry = store.view("t1").unwrap();
    assert_eq!(entry.deliveries.len(), 1);
    assert_eq!(entry.deliveries[0].session_id, id);
    let chat = world.app.thread(&id).unwrap();
    assert!(format!("{:?}", chat.items()).contains("hello there"));
    until("it finishes", || !chat.is_running());
    let list = vivianne_host::settings::tasks::list_in(&store, None, "", 1).unwrap();
    assert!(list.rows[0].deliveries[0].kept, "the thread is still saved");
}
