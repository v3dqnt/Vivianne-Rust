//! Tests for `items.rs`.

#[test]
fn an_item_reaches_the_interface_with_its_kind() {
    let value = serde_json::to_value(super::Item::User("hi".to_owned())).unwrap();
    assert_eq!(value, serde_json::json!({"kind": "user", "value": "hi"}));
}

use serde_json::json;

use super::*;

fn tool_start(id: &str) -> AgentEvent {
    AgentEvent::ToolStart {
        id: id.into(),
        name: "grep".into(),
        args: json!({"pattern": "x"}),
    }
}

fn tool_end(id: &str, output: &str, is_error: bool) -> AgentEvent {
    AgentEvent::ToolEnd {
        id: id.into(),
        name: "grep".into(),
        output: output.into(),
        is_error,
        details: Some(json!({"matches": 1})),
        args: None,
    }
}

#[allow(unnameable_test_items)]
#[test]
fn reasoning_grows_its_own_row_and_the_reply_starts_another() {
    let mut items = Vec::new();
    apply(&mut items, &AgentEvent::Thought("Let me ".into()));
    apply(&mut items, &AgentEvent::Thought("look.".into()));
    apply(&mut items, &AgentEvent::Text("Done.".into()));
    assert_eq!(
        items,
        [
            Item::Thought("Let me look.".into()),
            Item::Assistant("Done.".into())
        ]
    );
    #[allow(dead_code, unnameable_test_items)]
    #[test]
    fn what_memory_had_on_a_request_comes_back_as_its_own_row_not_as_something_the_person_said() {
        use vivianne_core::context::ContextSource;
        use vivianne_core::{Message, Role};
        let history = vec![
            Message::new(Role::User, "fix the parser"),
            Message::context("Earlier: the parser is in src/p.rs", ContextSource::Memory),
            Message::assistant("on it", vec![]),
        ];
        let items = from_history(&history);
        assert!(matches!(&items[0], Item::User(_)));
        assert!(
            matches!(&items[1], Item::Tool(t) if t.name == MEMORY_ROW && t.output.as_deref() == Some("Earlier: the parser is in src/p.rs"))
        );
        assert!(matches!(&items[2], Item::Assistant(_)));
    }

    #[allow(dead_code)]
    #[test]
    fn a_question_open_when_the_app_closed_comes_back_open_and_an_answered_one_does_not() {
        use vivianne_core::{Message, Role, ToolCall};
        let ask = |id: &str| ToolCall {
            id: id.into(),
            name: "ask".into(),
            args: json!({"questions": [{"id": "db", "question": "Which database?", "options": [{"label": "sqlite"}, {"label": "postgres"}]}]}),
        };
        let open = vec![
            Message::new(Role::User, "build it"),
            Message::assistant("", vec![ask("c1")]),
        ];
        let items = from_history(&open);
        assert!(matches!(&items[1], Item::Question { id, answer: None, .. } if id == "late-c1"));
        assert_eq!(items.len(), 2, "no row for the call that is asked again");

        let answered = vec![
            Message::new(Role::User, "build it"),
            Message::assistant("", vec![ask("c1")]),
            Message::tool_result("c1", "Which database? (db): sqlite"),
            Message::assistant("sqlite then", vec![]),
        ];
        assert!(
            from_history(&answered)
                .iter()
                .all(|i| !matches!(i, Item::Question { .. }))
        );

        // An earlier question, a later turn already moved on: not asked again.
        let moved_on = vec![
            Message::assistant("", vec![ask("c0")]),
            Message::new(Role::User, "never mind"),
            Message::assistant(
                "",
                vec![ToolCall {
                    id: "c2".into(),
                    name: "read".into(),
                    args: json!({}),
                }],
            ),
        ];
        let wrote_on = vec![
            Message::assistant("", vec![ask("c3")]),
            Message::new(Role::User, "skip that"),
        ];
        assert!(
            from_history(&wrote_on)
                .iter()
                .all(|i| !matches!(i, Item::Question { .. }))
        );
        assert!(
            from_history(&moved_on)
                .iter()
                .all(|i| !matches!(i, Item::Question { .. }))
        );
    }
}

#[test]
fn a_saved_conversation_comes_back_as_messages_and_tool_rows_without_the_checkpoint() {
    use vivianne_core::{Message, Role, ToolCall};
    let call = ToolCall {
        id: "c".into(),
        name: "read".into(),
        args: json!({"path": "a.rs"}),
    };
    let history = vec![
        Message::new(Role::User, "<compacted_history>\nsummary"),
        Message::new(Role::User, "look at a.rs"),
        Message::assistant("ok", vec![call]),
        Message::tool_result("c", "error: no such file"),
        Message::assistant("it is missing", vec![]),
    ];
    let items = from_history(&history);
    assert_eq!(items.len(), 4);
    assert!(matches!(&items[0], Item::User(t) if t == "look at a.rs"));
    assert!(
        matches!(&items[2], Item::Tool(t) if t.is_error && t.output.as_deref() == Some("error: no such file"))
    );
    assert!(matches!(&items[3], Item::Assistant(t) if t == "it is missing"));
}

#[test]
fn a_call_nobody_answered_is_not_shown_as_running_and_a_run_that_ends_settles_its_rows() {
    use vivianne_core::{Message, Role, ToolCall};
    let call = ToolCall {
        id: "c".into(),
        name: "consult_advisor".into(),
        args: json!({}),
    };
    let history = vec![
        Message::new(Role::User, "go"),
        Message::assistant("", vec![call]),
    ];
    let items = from_history(&history);
    assert!(
        matches!(&items[1], Item::Tool(t) if t.output.as_deref() == Some(CUT_OFF) && t.is_error)
    );

    let mut live = Vec::new();
    apply(&mut live, &tool_start("1"));
    apply(&mut live, &tool_start("2"));
    apply(&mut live, &tool_end("1", "ok", false));
    assert_eq!(settle(&mut live), vec![1]);
    assert!(settle(&mut live).is_empty());
    assert!(matches!(&live[0], Item::Tool(t) if t.output.as_deref() == Some("ok") && !t.is_error));
}

#[test]
fn text_pieces_grow_one_assistant_item() {
    let mut items = vec![Item::User("hi".into())];
    apply(&mut items, &AgentEvent::Text("Hel".into()));
    apply(&mut items, &AgentEvent::Text("lo".into()));
    assert_eq!(
        items,
        vec![Item::User("hi".into()), Item::Assistant("Hello".into())]
    );
}

#[test]
fn text_after_a_tool_starts_a_new_assistant_item() {
    let mut items = Vec::new();
    apply(&mut items, &AgentEvent::Text("a".into()));
    apply(&mut items, &tool_start("1"));
    apply(&mut items, &AgentEvent::Text("b".into()));
    assert_eq!(items.len(), 3);
    assert_eq!(items[2], Item::Assistant("b".into()));
}

#[test]
fn tool_end_fills_in_the_matching_tool_with_its_details() {
    let mut items = Vec::new();
    apply(&mut items, &tool_start("1"));
    apply(&mut items, &tool_start("2"));
    apply(&mut items, &tool_end("1", "boom", true));
    let Item::Tool(first) = &items[0] else {
        panic!("not a tool")
    };
    let Item::Tool(second) = &items[1] else {
        panic!("not a tool")
    };
    assert_eq!(
        (first.output.as_deref(), first.is_error),
        (Some("boom"), true)
    );
    assert_eq!(first.details, Some(json!({"matches": 1})));
    assert_eq!(second.output, None);
    assert_eq!(first.args["pattern"], "x");
}

#[test]
fn each_event_says_what_it_changed() {
    let mut items = Vec::new();
    assert_eq!(
        apply(&mut items, &AgentEvent::Text("a".into())),
        Change::Appended
    );
    assert_eq!(
        apply(&mut items, &AgentEvent::Text("b".into())),
        Change::Updated(0)
    );
    assert_eq!(apply(&mut items, &tool_start("1")), Change::Appended);
    assert_eq!(
        apply(&mut items, &tool_end("1", "ok", false)),
        Change::Updated(1)
    );
    assert_eq!(
        apply(&mut items, &tool_end("gone", "ok", false)),
        Change::Nothing
    );
    assert_eq!(apply(&mut items, &AgentEvent::Done), Change::Nothing);
}

#[test]
fn step_limit_adds_a_notice() {
    let mut items = Vec::new();
    apply(&mut items, &AgentEvent::StepLimit);
    assert!(matches!(
        items.as_slice(),
        [Item::Alert(NoticeKind::Warning, _)]
    ));
}

#[test]
fn only_a_problem_or_a_warning_leads_with_a_word() {
    assert_eq!(NoticeKind::Error.label(), Some("Error"));
    assert_eq!(NoticeKind::Warning.label(), Some("Warning"));
    assert_eq!(NoticeKind::Info.label(), None);
}

#[test]
fn a_tool_end_with_arguments_replaces_the_ones_from_its_start() {
    let mut items = Vec::new();
    apply(&mut items, &tool_start("t"));
    let end = AgentEvent::ToolEnd {
        id: "t".into(),
        name: "edit".into(),
        output: "ok".into(),
        is_error: false,
        details: None,
        args: Some(json!({"old_string": "a", "new_string": "b"})),
    };
    apply(&mut items, &end);
    let Item::Tool(tool) = &items[0] else {
        panic!("not a tool")
    };
    assert_eq!(tool.args["new_string"], "b");
}

#[test]
fn an_approval_waits_until_answered_and_is_answered_once() {
    let mut items = Vec::new();
    let ask = AgentEvent::Approval {
        id: "a1".into(),
        title: "Run tests".into(),
    };
    assert_eq!(apply(&mut items, &ask), Change::Appended);
    assert_eq!(answer_approval(&mut items, "a1", true), Some(0));
    assert_eq!(answer_approval(&mut items, "a1", false), None);
    assert_eq!(answer_approval(&mut items, "other", true), None);
    assert!(matches!(
        &items[0],
        Item::Approval {
            answer: Some(true),
            ..
        }
    ));
}
