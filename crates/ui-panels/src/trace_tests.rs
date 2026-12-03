//! The Trace tab against temporary files and a real test window.

use super::*;

#[test]
fn durations_read_as_a_person_would_say_them() {
    assert_eq!(duration(0), "0 ms");
    assert_eq!(duration(999), "999 ms");
    assert_eq!(duration(2_450), "2.4 s");
    assert_eq!(duration(125_000), "2m 5s");
}

#[test]
fn a_thread_never_saved_is_an_empty_trace_and_an_unchanged_one_is_not_read_again() {
    let dir = std::env::temp_dir().join(format!("viv-trace-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let query = Query::new(&dir);
    assert!(matches!(read(&query, "none", false, None), Some((None, Ok(r))) if r.is_empty()));
    let file = dir.join("t.json");
    std::fs::write(&file, "not a conversation").unwrap();
    let (stamp, got) = read(&query, "t", false, None).expect("read");
    assert!(got.is_err());
    assert!(read(&query, "t", false, stamp).is_none());
    assert!(
        read(&query, "t", true, stamp).is_some(),
        "a run starting changes what is shown"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn the_ledger_draws_folds_and_opens_a_record_in_a_window(cx: &mut gpui::TestAppContext) {
    use vivianne_core::{Message, Role, ToolCall};

    cx.update(gpui_kit::component::init);
    let (view, cx) = cx.add_window_view(TraceView::new);
    let call = ToolCall {
        id: "c".into(),
        name: "shell".into(),
        args: serde_json::json!({ "command": "ls" }),
    };
    let history = [
        Message::new(Role::User, "list it").at(1_000),
        Message::assistant(String::new(), vec![call]).at(2_000),
        Message::tool_result("c", "a.rs".to_owned()).at(2_500),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.show(trajectory::records(&history, false), cx);
            view.select(2, true, cx);
        });
    });
    cx.run_until_parked();
    cx.read(|cx| {
        let view = view.read(cx);
        assert_eq!(view.lines.len(), 4, "a heading and three records");
        assert_eq!(view.selected, Some(2));
        assert!(!view.follow);
    });
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.folded.insert(1);
            view.relist(cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| view.read(cx).lines.len()), 1);
}
