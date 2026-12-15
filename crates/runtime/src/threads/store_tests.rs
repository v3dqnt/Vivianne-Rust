//! Tests for `store.rs`.

use vivianne_core::Role;

use super::*;

fn fresh_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "viv-store-{name}-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).expect("dir");
    dir
}

const ID: &str = "22222222-2222-2222-2222-222222222222";

fn write_raw(dir: &Path, id: &str, json: &str) {
    std::fs::write(dir.join(format!("{id}.json")), json).expect("raw file");
}

#[test]
fn a_thread_says_where_it_came_from_and_how_much_was_said() {
    let dir = fresh_dir("info");
    save_in(&dir, &thread(ID, "/w", 5)).expect("saved");
    let made = info_in(&dir, ID).expect("info");
    assert_eq!(made.origin, "Created in Vivianne");
    assert_eq!(
        (made.turns, made.model.as_str(), made.workspace.as_str()),
        (1, "m", "/w")
    );
    let branched = fork_in(&dir, ID, 1).expect("fork");
    let from = info_in(&dir, &branched.id).expect("info");
    assert!(
        from.origin.starts_with("Branched in Vivianne from \"title"),
        "{}",
        from.origin
    );
    assert!(info_in(&dir, "no-such-thread").is_none());
    mark_imported_in(&dir, ID, "claude-acp").expect("marked");
    assert_eq!(
        info_in(&dir, ID).expect("info").origin,
        "Imported from claude-acp"
    );
}

#[test]
fn what_is_saved_says_which_format_it_is() {
    let dir = fresh_dir("stamp");
    save_in(&dir, &thread(ID, "/w", 1)).expect("saved");
    let first_line = std::fs::read_to_string(dir.join(format!("{ID}.jsonl"))).expect("file");
    let header: Value =
        serde_json::from_str(first_line.lines().next().expect("a header")).expect("json");
    assert_eq!(
        (header["type"].as_str(), header["version"].as_u64()),
        (Some("header"), Some(u64::from(formats::CURRENT)))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_thread_saved_before_formats_had_versions_is_carried_forward_and_its_source_is_kept() {
    let dir = fresh_dir("migrate");
    let old = format!(
        r#"{{"id":"{ID}","workspace":"/w","title":"Old","title_source":"auto","provider":"p","model":"m","updated_at":7,"history":[{{"role":"user","text":"hi"}}]}}"#
    );
    write_raw(&dir, ID, &old);
    let loaded = load_in(&dir, ID).expect("an older file still opens");
    assert_eq!((loaded.title.as_str(), loaded.history.len()), ("Old", 1));
    assert!(
        dir.join(format!("{ID}.jsonl")).exists() && !dir.join(format!("{ID}.json")).exists(),
        "kept as a log now"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join(format!("{ID}.v0.bak"))).expect("the source is kept"),
        old
    );
    // A second read changes nothing and does not touch the kept source.
    assert!(load_in(&dir, ID).is_some());
    assert_eq!(
        std::fs::read_to_string(dir.join(format!("{ID}.v0.bak"))).expect("backup"),
        old
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_thread_from_a_newer_vivianne_is_neither_read_nor_written_over_and_is_reported() {
    let dir = fresh_dir("newer");
    let newer = format!(
        r#"{{"id":"{ID}","workspace":"/w","history":[],"version":99,"only_the_future_knows":true}}"#
    );
    write_raw(&dir, ID, &newer);
    assert!(load_in(&dir, ID).is_none());
    let refusal = save_in(&dir, &thread(ID, "/w", 1)).unwrap_err();
    assert!(refusal.contains("newer Vivianne"), "{refusal}");
    assert_eq!(
        std::fs::read_to_string(dir.join(format!("{ID}.json"))).expect("file"),
        newer,
        "left exactly as it was"
    );
    let found = problems_in(&dir);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].file.starts_with(ID) && found[0].why.contains("newer Vivianne"),
        "{found:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_file_is_reported_by_name_and_does_not_hide_the_others() {
    let dir = fresh_dir("damaged");
    write_raw(&dir, "33333333-3333-3333-3333-333333333333", "{ not json");
    write_raw(
        &dir,
        "44444444-4444-4444-4444-444444444444",
        r#"{"id":"x"}"#,
    );
    let mut fine = thread(ID, "/w", 5);
    fine.history = vec![Message::new(Role::User, "hi")];
    save_in(&dir, &fine).expect("saved");
    let found = problems_in(&dir);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found.iter().any(|p| p.why.contains("not valid JSON"))
            && found
                .iter()
                .any(|p| p.why.contains("workspace") || p.why.contains("history"))
    );
    assert_eq!(
        list_in(&dir, "/w").len(),
        1,
        "the readable thread is still listed"
    );
    assert!(
        read_in(&dir, "nobody")
            .expect("no file is not an error")
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_thread_an_earlier_build_saved_as_one_file_opens_and_becomes_a_log() {
    let dir = fresh_dir("one-file");
    let current = format!(
        r#"{{"id":"{ID}","workspace":"/w","title":"T","title_source":"auto","provider":"p","model":"m","updated_at":3,"history":[{{"role":"user","text":"hi"}}],"version":1}}"#
    );
    write_raw(&dir, ID, &current);
    assert_eq!(load_in(&dir, ID).expect("opens").history.len(), 1);
    assert!(dir.join(format!("{ID}.jsonl")).exists() && dir.join(format!("{ID}.v1.bak")).exists());
    assert_eq!(
        list_in(&dir, "/w").len(),
        1,
        "listed once, not as both forms"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deleting_a_thread_removes_its_log_and_every_kept_generation() {
    let dir = fresh_dir("delete-all");
    let mut long = thread(ID, "/w", 1);
    long.history = (0..4)
        .map(|i| Message::new(Role::User, format!("m{i}")))
        .collect();
    save_in(&dir, &long).expect("saved");
    save_in(&dir, &thread(ID, "/w", 2)).expect("condensed");
    assert_eq!(log::generations(&dir, ID), [1]);
    delete_in(&dir, ID).expect("deleted");
    assert!(log::generations(&dir, ID).is_empty() && load_in(&dir, ID).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_checkpoint_makes_the_thread_then_updates_it_without_touching_its_title() {
    let dir = fresh_dir("checkpoint");
    let first = vec![Message::new(Role::User, "fix the parser please")];
    checkpoint_in(&dir, ID, "/w", "p", "m", Mode::Auto, &first)
        .expect("the first checkpoint makes the thread");
    let made = load_in(&dir, ID).expect("exists");
    assert_eq!(
        (
            made.workspace.as_str(),
            made.history.len(),
            made.model.as_str()
        ),
        ("/w", 1, "m")
    );
    assert!(
        made.title.to_lowercase().contains("parser"),
        "{}",
        made.title
    );
    let mut renamed = made.clone();
    renamed.title = "My name for it".to_owned();
    renamed.title_source = "user".to_owned();
    save_in(&dir, &renamed).expect("saved");
    let more = vec![
        first[0].clone(),
        Message::assistant("done".to_owned(), Vec::new()),
    ];
    checkpoint_in(&dir, ID, "/elsewhere", "other", "other", Mode::Plan, &more).expect("updates");
    let updated = load_in(&dir, ID).expect("exists");
    assert_eq!(
        (
            updated.history.len(),
            updated.title.as_str(),
            updated.title_source.as_str()
        ),
        (2, "My name for it", "user")
    );
    assert_eq!(
        (updated.workspace.as_str(), updated.model.as_str()),
        ("/w", "m"),
        "an existing thread keeps its own settings"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_checkpoint_never_writes_over_a_thread_it_cannot_read() {
    let dir = fresh_dir("checkpoint-newer");
    let newer = format!(r#"{{"id":"{ID}","workspace":"/w","history":[],"version":99}}"#);
    write_raw(&dir, ID, &newer);
    assert!(
        checkpoint_in(
            &dir,
            ID,
            "/w",
            "p",
            "m",
            Mode::Auto,
            &[Message::new(Role::User, "hi")]
        )
        .is_err()
    );
    assert_eq!(
        std::fs::read_to_string(dir.join(format!("{ID}.json"))).expect("file"),
        newer
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_fork_is_a_new_thread_with_the_earlier_turns_and_the_original_is_untouched() {
    let dir = std::env::temp_dir().join(format!("viv-fork-{}", uuid::Uuid::new_v4().simple()));
    let mut original = thread("11111111-1111-1111-1111-111111111111", "/w", 5);
    original.title = "Fix the parser".to_owned();
    original.history = vec![
        Message::new(Role::User, "one"),
        Message::assistant("a".to_owned(), Vec::new()),
        Message::new(Role::User, "two"),
        Message::assistant("b".to_owned(), Vec::new()),
    ];
    save_in(&dir, &original).expect("saved");
    let forked = fork_in(&dir, &original.id, 2).expect("forked");
    assert_ne!(forked.id, original.id);
    assert_eq!(forked.title, "Fix the parser (fork)");
    assert_eq!(forked.history.len(), 2);
    assert_eq!(
        load_in(&dir, &forked.id).expect("saved fork").history.len(),
        2
    );
    assert_eq!(
        load_in(&dir, &original.id).expect("original").history.len(),
        4
    );
    assert!(fork_in(&dir, &original.id, 3).is_err() && fork_in(&dir, "nope", 1).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

fn thread(id: &str, workspace: &str, updated_at: u64) -> SavedThread {
    SavedThread {
        id: id.into(),
        workspace: workspace.into(),
        title: format!("title {id}"),
        title_source: "auto".into(),
        provider: "p".into(),
        model: "m".into(),
        mode: Mode::Ask,
        updated_at,
        history: vec![Message::new(Role::User, "hi")],
        parent: None,
    }
}

#[test]
fn threads_round_trip_are_listed_newest_first_per_project_and_ids_cannot_escape() {
    let dir = std::env::temp_dir().join(format!("viv-threads-{}", uuid::Uuid::new_v4()));
    save_in(&dir, &thread("a", "/p1", 10)).unwrap();
    save_in(&dir, &thread("b", "/p1", 20)).unwrap();
    save_in(&dir, &thread("c", "/p2", 30)).unwrap();
    let mut empty = thread("d", "/p1", 40);
    empty.history.clear();
    save_in(&dir, &empty).unwrap();
    std::fs::write(dir.join("broken.json"), "{not json").unwrap();

    let ids: Vec<_> = list_in(&dir, "/p1").into_iter().map(|s| s.id).collect();
    assert_eq!(
        ids,
        ["b", "a"],
        "newest first; other projects, empty threads and unreadable files left out"
    );
    assert_eq!(load_in(&dir, "a"), Some(thread("a", "/p1", 10)));

    assert!(save_in(&dir, &thread("../evil", "/p1", 1)).is_err());
    assert!(load_in(&dir, "../a").is_none() && delete_in(&dir, "../a").is_err());
    delete_in(&dir, "a").unwrap();
    delete_in(&dir, "a").unwrap();
    assert!(load_in(&dir, "a").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
