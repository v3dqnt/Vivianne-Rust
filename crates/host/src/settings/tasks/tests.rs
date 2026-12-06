use vivianne_runtime::schedule::store::Store;

use super::*;

const AT: i64 = 1_800_000_000_000;

fn store(name: &str) -> (Store, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("viv-host-tasks-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("a folder");
    (Store::at(&dir.join("schedules.json")), dir)
}

fn saved(store: &Store, title: &str) -> form::Form {
    let mut new = form::open_in(store, None, AT).expect("a form");
    new.fields.title = title.to_owned();
    new.fields.prompt = "Say what changed.".to_owned();
    new.fields.repeat = "daily".to_owned();
    form::save_in(store, &new, AT).expect("saved")
}

#[test]
fn a_new_task_is_saved_listed_searched_paused_and_deleted() {
    let (store, dir) = store("list");
    let task = saved(&store, "Morning report");
    let id = task.id.clone().expect("an id");
    let list = list_in(
        &store,
        wanted(Some("enabled")).expect("a state"),
        "morning",
        AT,
    )
    .expect("listed");
    assert_eq!((list.rows.len(), list.total, list.has_ended), (1, 1, false));
    assert!(
        list_in(&store, None, "evening", AT)
            .expect("listed")
            .rows
            .is_empty()
    );
    set_active_in(&store, &id, false, list.rows[0].updated_at, AT + 1).expect("paused");
    assert_eq!(
        list_in(&store, None, "", AT).expect("listed").rows[0].state,
        "paused"
    );
    assert!(
        set_active_in(&store, &id, true, task.seen, AT + 2).is_err(),
        "the copy seen before the pause"
    );
    delete_in(&store, &id).expect("deleted");
    assert_eq!(list_in(&store, None, "", AT).expect("listed").total, 0);
    assert!(wanted(Some("gone")).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_form_refuses_what_the_rules_refuse() {
    let (store, dir) = store("refuse");
    let mut new = form::open_in(&store, None, AT).expect("a form");
    assert!(form::savable_in(&store, &new, AT).is_err(), "no title yet");
    new.fields.title = "T".to_owned();
    new.fields.prompt = "P".to_owned();
    assert_eq!(form::savable_in(&store, &new, AT), Ok(true));
    new.fields.repeat = "sometimes".to_owned();
    assert!(form::save_in(&store, &new, AT).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_task_changed_elsewhere_is_not_written_over_and_review_keeps_what_was_typed() {
    let (store, dir) = store("stale");
    let first = saved(&store, "Report");
    assert_eq!(
        form::savable_in(&store, &first, AT),
        Ok(false),
        "nothing changed"
    );
    let mut mine = first.clone();
    mine.fields.title = "My title".to_owned();
    let mut theirs = first.clone();
    theirs.fields.prompt = "Their prompt".to_owned();
    form::save_in(&store, &theirs, AT + 1).expect("saved first");
    assert!(form::save_in(&store, &mine, AT + 2).is_err());
    let merged = form::review_in(&store, &mine).expect("merged");
    assert_eq!(
        (merged.fields.title.as_str(), merged.fields.prompt.as_str()),
        ("My title", "Their prompt")
    );
    let after = form::save_in(&store, &merged, AT + 3).expect("saved");
    assert_eq!(after.fields, merged.fields);
    let _ = std::fs::remove_dir_all(dir);
}
