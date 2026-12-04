//! The Trace tab in a real test window. What it reads is tested in the host.

use super::*;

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
