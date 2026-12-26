use serde_json::json;
use vivianne_core::{Message, Role, ToolCall};

use super::*;

#[allow(clippy::default_trait_access)]
fn thread(id: &str, age_days: u64) -> SavedThread {
    let at = 2_000_000_000;
    let mut history = vec![Message::new(
        Role::User,
        "Add a login page to the app in C:/Users/jane/work/app",
    )];
    let mut call = Message::new(Role::Assistant, "Writing it");
    call.tool_calls = vec![
        ToolCall {
            id: "1".into(),
            name: "write".into(),
            args: json!({ "path": "src/pages/login.rs", "content": "x" }),
        },
        ToolCall {
            id: "2".into(),
            name: "shell".into(),
            args: json!({ "command": "cargo test -p app" }),
        },
        ToolCall {
            id: "3".into(),
            name: "read".into(),
            args: json!({ "path": "src/lib.rs" }),
        },
    ];
    history.push(call);
    history.push(Message::new(
        Role::Tool,
        "Error: key sk-ant-api03-AAAAAAAAAAAAAAAAAAAAAAAAAAAA was rejected",
    ));
    history.push(Message::new(Role::Assistant, "Done: the page is in."));
    SavedThread {
        origin: crate::threads::origin::Origin::default(),
        id: id.to_owned(),
        workspace: "C:/Users/jane/work/app".to_owned(),
        title: "Login page".to_owned(),
        title_source: "auto".to_owned(),
        provider: "anthropic".to_owned(),
        model: "m".to_owned(),
        mode: Default::default(),
        updated_at: at - age_days * 86_400,
        history,
        parent: None,
    }
}

fn dir(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "viv-dormant-{name}-{}",
        uuid::Uuid::new_v4().simple()
    ))
}

#[test]
fn the_context_file_is_read_from_the_tool_calls_and_holds_no_secret() {
    let digest = digest::build(&thread("a", 100));
    assert_eq!(
        digest.edited,
        vec![digest::Counted {
            name: "src/pages/login.rs".into(),
            count: 1
        }]
    );
    assert!(digest.directories.contains(&"src/pages".to_owned()));
    assert_eq!(digest.commands[0].name, "cargo test");
    assert_eq!(digest.failures, 1);
    let text = digest::render(&digest);
    assert!(!text.contains("sk-ant-api03"), "{text}");
    assert!(text.contains("Login page") && text.contains("src/pages/login.rs"));
}

#[test]
fn a_model_reply_is_used_only_if_it_is_exactly_what_was_asked() {
    let mut digest = digest::build(&thread("a", 100));
    assert!(digest::apply_reply(&mut digest, "Sure! here you go").is_err());
    assert!(digest::apply_reply(&mut digest, r#"{"summary":"x","extra":1}"#).is_err());
    digest::apply_reply(
        &mut digest,
        "```json\n{\"summary\":\"Built the page.\",\"open\":[\"add tests\"]}\n```",
    )
    .unwrap();
    assert!(digest.written_by_model && digest.open == vec!["add tests".to_owned()]);
}

#[test]
fn only_an_old_thread_that_is_not_a_forks_source_is_shrunk_and_it_can_be_restored() {
    let dir = dir("shrink");
    let at = 2_000_000_000;
    let old = thread("old", 100);
    let young = thread("young", 10);
    store::save_to(&dir, &old).unwrap();
    store::save_to(&dir, &young).unwrap();
    assert!(
        shrink_in(&dir, "young", &digest::build(&young), at).is_err(),
        "too young"
    );
    shrink_in(&dir, "old", &digest::build(&old), at).unwrap();
    let after = store::read_thread_in(&dir, "old").unwrap().unwrap();
    assert_eq!(after.title, "Login page", "the name is untouched");
    assert_eq!(after.updated_at, old.updated_at);
    assert!(is_shrunk(&after) && after.history.len() == 1);
    assert!(after.history[0].text.contains("src/pages/login.rs"));
    assert!(
        shrink_in(&dir, "old", &digest::build(&old), at).is_err(),
        "not twice"
    );
    assert!(candidates_in(&dir, at).is_empty());
    let listed = restorable_in(&dir, now());
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].title, "Login page");
    assert_eq!(listed[0].days_left, 30);
    restore_in(&dir, "old", at).unwrap();
    let back = store::read_thread_in(&dir, "old").unwrap().unwrap();
    assert_eq!(back.history, old.history);
    assert_eq!(back.updated_at, at, "restoring counts as touching it");
    assert!(
        candidates_in(&dir, at).is_empty(),
        "so it does not shrink again tomorrow"
    );
    assert!(restorable_in(&dir, now()).is_empty());
}

#[test]
fn a_thread_carried_on_after_it_shrank_is_not_overwritten_by_its_copy() {
    let dir = dir("carried");
    let at = 2_000_000_000;
    let old = thread("old", 100);
    store::save_to(&dir, &old).unwrap();
    shrink_in(&dir, "old", &digest::build(&old), at).unwrap();
    let mut carried = store::read_thread_in(&dir, "old").unwrap().unwrap();
    carried
        .history
        .push(Message::new(Role::User, "and one more thing"));
    store::save_to(&dir, &carried).unwrap();
    assert!(restore_in(&dir, "old", at).is_err());
    assert_eq!(
        store::read_thread_in(&dir, "old")
            .unwrap()
            .unwrap()
            .history
            .len(),
        2
    );
    assert!(
        restorable_in(&dir, now()).is_empty(),
        "nothing to offer once it is whole again"
    );
}

#[test]
fn a_thread_a_fork_came_from_is_left_whole() {
    let dir = dir("fork");
    let at = 2_000_000_000;
    let source = thread("source", 100);
    store::save_to(&dir, &source).unwrap();
    let fork = store::fork_to(&dir, "source", 1).unwrap();
    assert!(log::parent_of(&dir, &fork.id).is_some());
    assert!(!candidates_in(&dir, at).contains(&"source".to_owned()));
    assert!(shrink_in(&dir, "source", &digest::build(&source), at).is_err());
}

#[test]
fn copies_older_than_the_grace_are_forgotten() {
    let dir = dir("grace");
    std::fs::create_dir_all(folder(&dir)).unwrap();
    std::fs::write(full_file(&dir, "x"), b"x").unwrap();
    assert_eq!(forget_old_copies_in(&dir, now()), 0, "just written");
    assert_eq!(forget_old_copies_in(&dir, now() + GRACE + 10), 1);
}
