use crate::{folder, in_own_home, say, world};

#[test]
fn a_thread_is_listed_open_then_on_disk_once_closed_and_opens_again() {
    if !in_own_home() {
        return;
    }
    let world = world();
    let chat = world.app.new_thread().unwrap();
    let id = chat.thread_id();
    assert!(world.app.take_updates(&id).is_some());
    assert!(
        world.app.take_updates(&id).is_none(),
        "the stream is given once"
    );
    say(&chat, "hello there");

    let sidebar = world.app.sidebar();
    assert_eq!(sidebar.name, "alpha");
    assert_eq!(sidebar.open.len(), 1);
    assert!(
        sidebar.saved.is_empty(),
        "an open thread is not listed twice"
    );

    assert!(world.app.close(&id));
    assert!(!world.app.close(&id));
    let rows = world.app.thread_rows();
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].open);
    assert_eq!(world.app.sidebar().saved[0].id, id);

    let again = world.app.open_saved(&id).unwrap();
    assert_eq!(again.thread_id(), id);
    assert!(!again.is_empty());
    assert!(std::sync::Arc::ptr_eq(
        &world.app.open_saved(&id).unwrap(),
        &again
    ));
    assert!(world.app.open_saved("no-such-thread").is_err());
}

#[test]
fn switching_project_replaces_an_empty_thread_and_keeps_a_used_one() {
    if !in_own_home() {
        return;
    }
    let world = world();
    let beta = folder("beta");
    let empty = world.app.new_thread().unwrap().thread_id();
    let second = world.app.switch(&beta, Some(&empty)).unwrap();
    assert!(world.app.thread(&empty).is_none(), "nothing was said in it");
    assert_eq!(world.app.workspace(), beta);
    assert_eq!(second.workspace(), beta);

    say(&second, "keep me");
    let third = world
        .app
        .switch(&folder("alpha"), Some(&second.thread_id()))
        .unwrap();
    assert!(world.app.thread(&second.thread_id()).is_some());
    assert_eq!(third.workspace(), folder("alpha"));
    assert!(world.app.switch(&world.home.join("nowhere"), None).is_err());

    // Home lists every open thread; the sidebar only this project's.
    assert_eq!(world.app.sidebar().open.len(), 1);
    assert_eq!(world.app.thread_rows().len(), 2);
    let folders = world.app.folders();
    assert!(folders.iter().any(|f| f.name == "alpha" && f.current));
    assert!(folders.iter().any(|f| f.name == "beta" && !f.current));

    world.app.go_to(&second.thread_id()).unwrap();
    assert_eq!(world.app.workspace(), beta);
}

#[test]
fn a_saved_thread_opens_in_the_folder_it_was_written_in() {
    if !in_own_home() {
        return;
    }
    let world = world();
    let chat = world.app.new_thread().unwrap();
    say(&chat, "in alpha");
    world.app.close(&chat.thread_id());
    world.app.browse(&folder("beta")).unwrap();
    assert_eq!(
        world.app.open_saved(&chat.thread_id()).unwrap().workspace(),
        folder("alpha")
    );
}

#[test]
fn a_banner_is_kept_for_its_project_and_only_a_picture_is() {
    if !in_own_home() {
        return;
    }
    let world = world();
    let picture = folder("alpha").join("top.png");
    std::fs::write(&picture, b"png").unwrap();
    assert!(
        world
            .app
            .set_banner(Some(&folder("alpha").join("a.exe")))
            .is_err()
    );
    world.app.set_banner(Some(&picture)).unwrap();
    assert_eq!(
        world.app.sidebar().banner,
        Some(picture.display().to_string())
    );
    world.app.set_banner(None).unwrap();
    assert_eq!(world.app.sidebar().banner, None);
}

#[test]
fn an_exported_thread_is_written_where_asked_and_the_thread_says_so() {
    if !in_own_home() {
        return;
    }
    let world = world();
    let chat = world.app.new_thread().unwrap();
    say(&chat, "write this down");
    let id = chat.thread_id();
    let target = world.app.export_target(&id, false).unwrap();
    assert!(target.name.ends_with(".md"), "{}", target.name);
    let file = world.home.join("out.md");
    world.app.export(&id, &file, false);
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("write this down")
    );
    let last = format!("{:?}", chat.items().last());
    assert!(last.contains("secrets removed"), "{last}");
}

#[allow(clippy::cloned_ref_to_slice_refs)]
#[test]
fn a_task_cut_off_by_closing_is_offered_once() {
    if !in_own_home() {
        return;
    }
    let world = world();
    let chat = world.app.new_thread().unwrap();
    say(&chat, "long work");
    let id = chat.thread_id();
    world.app.close(&id);
    let _ = vivianne_runtime::ledger::begin(
        &id,
        "long work",
        Some(&folder("alpha").display().to_string()),
        None,
        None,
    );
    assert_eq!(world.app.offer_resumable(), [id.clone()]);
    assert!(world.app.thread(&id).is_some());
    world.app.close(&id);
    assert!(world.app.offer_resumable().is_empty());
}
