//! The screen against a store in a temporary folder and a real test window.

use gpui::TestAppContext;
use vivianne_runtime::schedule::board::Draft;

use super::*;

#[gpui::test]
fn a_task_is_made_edited_and_a_change_made_elsewhere_keeps_the_draft(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let dir = std::env::temp_dir().join(format!("viv-tasks-view-{}", std::process::id()));
    let store = Store::at(&dir.join("schedules.json"));
    let mut draft = Draft::new(now(), "UTC");
    draft.title = "Report".into();
    draft.prompt = "Summarise".into();
    store
        .add(draft.create("t", now()).expect("task"))
        .expect("added");

    let at = store.clone();
    let (view, cx) = cx.add_window_view(|window, cx| TasksView::on(at, window, cx));
    cx.run_until_parked();
    let entry = cx.read(|cx| view.read(cx).entries[0].clone());
    cx.update(|window, cx| view.update(cx, |view, cx| view.open(Some(entry), window, cx)));
    cx.run_until_parked();
    assert_eq!(
        cx.read(|cx| view.read(cx).editor.as_ref().map(|e| e.savable(cx))),
        Some(Ok(false)),
        "nothing changed yet"
    );

    // Someone else renames it; saving our own change must not overwrite that.
    let elsewhere = Patch {
        title: Some("Theirs".into()),
        ..Patch::default()
    };
    store.edit("t", &elsewhere, None, now()).expect("edited");
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            let editor = view.editor.as_mut().expect("open");
            editor.repeat = vivianne_runtime::schedule::board::Repeat::Daily;
            view.save(cx);
            let _ = window;
        });
    });
    cx.run_until_parked();
    assert!(
        cx.read(|cx| view.read(cx).problem.is_some()),
        "the conflict is said"
    );
    assert_eq!(store.view("t").expect("there").task.title, "Theirs");
    let kept = cx.read(|cx| view.read(cx).editor.as_ref().map(|e| e.draft(cx).repeat));
    assert_eq!(kept, Some(vivianne_runtime::schedule::board::Repeat::Daily));
    let _ = std::fs::remove_dir_all(dir);
}
