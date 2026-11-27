use super::*;
use crate::schedule::store::Delivery;

/// 2027-01-15 08:00:00 UTC.
const NOW: i64 = 1_800_000_000_000;

fn store(name: &str) -> (std::path::PathBuf, Store) {
    let dir = std::env::temp_dir().join(format!(
        "viv-board-{name}-{}",
        uuid::Uuid::new_v4().simple()
    ));
    let store = Store::at(&dir.join("schedules.json"));
    (dir, store)
}

fn draft(repeat: Repeat) -> Draft {
    let mut draft = Draft::new(NOW, "UTC");
    draft.title = "Report".into();
    draft.prompt = "Summarise".into();
    draft.repeat = repeat;
    draft
}

fn entry(repeat: Repeat, id: &str) -> Entry {
    Entry {
        task: draft(repeat).create(id, NOW).expect("task"),
        deliveries: Vec::new(),
    }
}

#[test]
fn every_kind_of_repeat_the_form_writes_reads_back_the_same() {
    for repeat in Repeat::ALL {
        let written = draft(repeat);
        let task = written.create("t", NOW).expect("task");
        let read = Draft::of(&task, "UTC");
        assert_eq!(read.repeat, repeat);
        assert_eq!(read.timing(), written.timing(), "{repeat:?}");
        assert!(
            read.patch(&task, "UTC").expect("valid").is_none(),
            "{repeat:?}: unchanged"
        );
    }
}

#[test]
fn only_what_changed_is_saved_so_a_new_title_does_not_move_the_next_run() {
    let task = draft(Repeat::Hours).create("t", NOW).expect("task");
    let mut edited = Draft::of(&task, "UTC");
    edited.title = "Other".into();
    let patch = edited.patch(&task, "UTC").expect("valid").expect("changed");
    assert!(
        patch.title.is_some()
            && patch.timing.is_none()
            && patch.prompt.is_none()
            && patch.target.is_none()
    );
    edited.every = "2".into();
    assert!(
        edited
            .patch(&task, "UTC")
            .expect("valid")
            .expect("changed")
            .timing
            .is_some()
    );
}

#[test]
fn the_form_refuses_what_the_schedule_would() {
    let refused = |change: fn(&mut Draft)| {
        let mut d = draft(Repeat::Daily);
        change(&mut d);
        d.create("t", NOW).expect_err("refused")
    };
    assert!(refused(|d| d.time = "25:00".into()).contains("HH:MM"));
    assert!(refused(|d| d.zone = "Mars/Base".into()).contains("time zone"));
    assert!(refused(|d| d.title = " ".into()).contains("title"));
    assert!(
        refused(|d| {
            d.repeat = Repeat::Once;
            d.date = "2020-01-01".into();
        })
        .len()
            > 1
    );
    let mut often = draft(Repeat::Minutes);
    often.every = "0".into();
    assert!(often.timing().is_err());
}

#[test]
fn a_one_time_task_past_its_time_is_ended_and_only_ended_ones_are_cleared() {
    let (dir, store) = store("clear");
    for (id, repeat) in [
        ("once", Repeat::Once),
        ("paused", Repeat::Daily),
        ("on", Repeat::Daily),
    ] {
        store.add(entry(repeat, id).task).expect("added");
    }
    let off = Patch {
        active: Some(false),
        ..Patch::default()
    };
    store.edit("paused", &off, None, NOW).expect("paused");
    let due = store.due(NOW + 86_400_000 * 2).expect("due");
    let once = due
        .iter()
        .find(|d| d.entry.task.id == "once")
        .expect("the one-time task");
    store
        .delivered(once, "s", NOW + 86_400_000 * 2)
        .expect("delivered");
    let later = NOW + 86_400_000 * 2;
    let at = |id: &str| state(&store.view(id).expect("there"), later);
    assert_eq!(
        (at("once"), at("paused"), at("on")),
        (State::Ended, State::Paused, State::Enabled)
    );
    assert_eq!(clear_ended(&store, later).expect("cleared"), 1);
    assert!(
        store.view("once").is_err() && store.view("paused").is_ok() && store.view("on").is_ok()
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn running_now_delivers_without_moving_the_schedule() {
    let (dir, store) = store("now");
    let added = store.add(entry(Repeat::Daily, "t").task).expect("added");
    let due = run_now(added.clone(), NOW);
    store.delivered(&due, "session", NOW).expect("delivered");
    let after = store.view("t").expect("there");
    assert!(after.task.active);
    assert_eq!(after.task.scheduled_at, added.task.scheduled_at);
    assert_eq!(
        after.deliveries,
        [Delivery {
            occurrence_at: NOW,
            delivered_at: NOW,
            session_id: "session".into()
        }]
    );
    assert_eq!(linked(&after.task.target), Some("session"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_list_filters_by_state_and_searches_title_prompt_and_conversation() {
    let mut one = entry(Repeat::Daily, "t");
    one.task.target = Target::Session {
        session_id: "abc-123".into(),
    };
    assert!(shown(&one, None, "", NOW) && shown(&one, Some(State::Enabled), "SUMMAR", NOW));
    assert!(shown(&one, None, "abc-1", NOW) && !shown(&one, None, "nothing", NOW));
    assert!(!shown(&one, Some(State::Paused), "", NOW));
}

#[test]
fn a_run_is_queued_until_taken_out() {
    ask_to_run("queued-test");
    assert!(is_queued("queued-test") && queued().contains(&"queued-test".to_owned()));
    dequeue("queued-test");
    assert!(!is_queued("queued-test"));
}

#[test]
fn reviewing_after_a_conflict_keeps_their_change_and_mine() {
    let base = draft(Repeat::Daily);
    let mut mine = base.clone();
    mine.time = "17:00".into();
    let mut theirs = base.clone();
    theirs.title = "Theirs".into();
    let got = mine.over(&base, theirs);
    assert_eq!((got.title.as_str(), got.time.as_str()), ("Theirs", "17:00"));
}

#[test]
fn a_one_time_task_run_early_and_then_paused_is_paused_not_ended() {
    let (dir, store) = store("early");
    let added = store.add(entry(Repeat::Once, "t").task).expect("added");
    store
        .delivered(&run_now(added, NOW), "s", NOW)
        .expect("delivered");
    let off = Patch {
        active: Some(false),
        ..Patch::default()
    };
    store.edit("t", &off, None, NOW).expect("paused");
    assert_eq!(state(&store.view("t").expect("there"), NOW), State::Paused);
    assert_eq!(clear_ended(&store, NOW).expect("cleared"), 0);
    let _ = std::fs::remove_dir_all(dir);
}
