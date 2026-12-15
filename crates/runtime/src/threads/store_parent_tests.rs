//! Tests for `store.rs`.

use super::*;

#[test]
fn a_branch_keeps_its_parent_through_saves_that_do_not_know_about_it() {
    let dir = std::env::temp_dir().join(format!("viv-parent-{}", uuid::Uuid::new_v4().simple()));
    let original = SavedThread {
        id: "11111111-1111-1111-1111-111111111111".into(),
        workspace: "/w".into(),
        title: "t".into(),
        title_source: "auto".into(),
        provider: "p".into(),
        model: "m".into(),
        mode: Mode::Ask,
        updated_at: 1,
        history: vec![
            Message::new(user_role(), "one"),
            Message::assistant("a".to_owned(), Vec::new()),
            Message::new(user_role(), "two"),
        ],
        parent: None,
    };
    save_in(&dir, &original).expect("saved");
    let forked = fork_in(&dir, &original.id, 2).expect("forked");
    assert_eq!(
        forked.parent,
        Some(Parent {
            thread: original.id.clone(),
            turn: 2
        })
    );
    // What a screen saves: the same thread, built without a parent.
    let mut resaved = forked.clone();
    resaved.parent = None;
    resaved.history.push(Message::new(user_role(), "more"));
    save_in(&dir, &resaved).expect("saved again");
    assert_eq!(
        load_in(&dir, &forked.id).expect("exists").parent,
        forked.parent
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn user_role() -> vivianne_core::Role {
    vivianne_core::Role::User
}
