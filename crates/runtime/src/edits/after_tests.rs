use serde_json::json;
use vivianne_core::{Message, Role, ToolCall};

use super::*;

fn reply(calls: &[(&str, &str, Value)]) -> Message {
    let calls = calls
        .iter()
        .map(|(id, name, args)| ToolCall {
            id: (*id).into(),
            name: (*name).into(),
            args: args.clone(),
        })
        .collect();
    Message::assistant("working".to_owned(), calls)
}

fn done(id: &str, failed: bool) -> Message {
    Message::tool_result(id, "output".to_owned()).failing(failed)
}

fn write(id: &str) -> (&str, &str, Value) {
    (id, "write", json!({ "path": "src/a.rs", "content": "x" }))
}

fn shell<'a>(id: &'a str, command: &str) -> (&'a str, &'a str, Value) {
    (id, "shell", json!({ "command": command }))
}

fn summary_of(after: &AfterEdits) -> Vec<(&str, &str, bool)> {
    after
        .ran
        .iter()
        .map(|r| (r.tool.as_str(), r.summary.as_str(), r.failed))
        .collect()
}

#[test]
fn a_write_then_a_failing_test_run_lists_the_run_as_failed() {
    let turn = [
        Message::new(Role::User, "fix it"),
        reply(&[write("w")]),
        done("w", false),
        reply(&[
            shell("s", "cargo test"),
            ("d", "diagnostics", json!({ "path": "src/a.rs" })),
        ]),
        done("s", true),
        done("d", false),
    ];
    let after = after_last_edit(&turn);
    assert!(after.edited);
    assert_eq!(
        summary_of(&after),
        [
            ("shell", "cargo test", true),
            ("diagnostics", "src/a.rs", false)
        ]
    );
}

#[test]
fn a_write_with_nothing_after_is_edited_and_ran_nothing() {
    let turn = [
        Message::new(Role::User, "fix it"),
        reply(&[write("w")]),
        done("w", false),
    ];
    assert_eq!(
        after_last_edit(&turn),
        AfterEdits {
            edited: true,
            ran: Vec::new()
        }
    );
}

#[test]
fn a_turn_with_no_write_made_no_edits() {
    let turn = [
        Message::new(Role::User, "look"),
        reply(&[shell("s", "ls")]),
        done("s", false),
    ];
    assert_eq!(
        after_last_edit(&turn),
        AfterEdits {
            edited: false,
            ran: Vec::new()
        }
    );
    assert_eq!(
        after_last_edit(&[]),
        AfterEdits {
            edited: false,
            ran: Vec::new()
        }
    );
}

#[test]
fn only_what_came_after_the_last_edit_counts() {
    let turn = [
        Message::new(Role::User, "fix it"),
        reply(&[write("w1"), shell("s1", "cargo check")]),
        done("w1", false),
        done("s1", false),
        reply(&[
            ("e", "edit", json!({ "path": "src/b.rs" })),
            shell("s2", "cargo test"),
        ]),
        done("e", false),
        done("s2", false),
    ];
    assert_eq!(
        summary_of(&after_last_edit(&turn)),
        [("shell", "cargo test", false)]
    );
}

#[test]
fn an_edit_that_failed_is_not_the_last_edit() {
    let turn = [
        Message::new(Role::User, "fix it"),
        reply(&[write("w")]),
        done("w", false),
        reply(&[shell("s", "cargo build")]),
        done("s", false),
        reply(&[("e", "edit", json!({ "path": "src/a.rs" }))]),
        done("e", true),
    ];
    assert_eq!(
        summary_of(&after_last_edit(&turn)),
        [("shell", "cargo build", false), ("edit", "src/a.rs", true)]
    );
    let only_failed = [reply(&[write("w")]), done("w", true)];
    assert!(!after_last_edit(&only_failed).edited);
}

#[test]
fn a_long_command_is_cut_to_one_line_and_secrets_are_masked() {
    let long = format!("echo {}", "x".repeat(300));
    let turn = [reply(&[
        write("w"),
        shell("a", &long),
        shell("b", "first\nsecond"),
    ])];
    let after = after_last_edit(&turn);
    assert_eq!(after.ran[0].summary.chars().count(), SUMMARY_MOST);
    assert!(after.ran[0].summary.ends_with('…'));
    assert_eq!(after.ran[1].summary, "first");
    let secret = [reply(&[
        write("w"),
        shell("a", "curl -H sk-abcdefghij1234567890abcd"),
    ])];
    assert!(
        !after_last_edit(&secret).ran[0]
            .summary
            .contains("abcdefghij1234567890")
    );
}

#[test]
fn a_moment_finds_its_turn_by_number_and_by_its_message() {
    let history = [
        Message::new(Role::User, "first job"),
        reply(&[write("w1")]),
        done("w1", false),
        Message::new(Role::User, "\n  second job  \nmore"),
        reply(&[write("w2"), shell("s", "cargo test")]),
        done("w2", false),
        done("s", true),
    ];
    let at = |turn: u64, prompt: &str| Origin {
        thread: Some("t".into()),
        turn: Some(turn),
        prompt: Some(prompt.into()),
    };
    let second = after_edits_in(&history, &at(2, "second job")).expect("found");
    assert_eq!(summary_of(&second), [("shell", "cargo test", true)]);
    let first = after_edits_in(&history, &at(1, "first job")).expect("found");
    assert_eq!(
        first,
        AfterEdits {
            edited: true,
            ran: Vec::new()
        }
    );
    // The history was cut or condensed: the turn is gone, or another message sits where it was.
    assert_eq!(after_edits_in(&history, &at(3, "third job")), None);
    assert_eq!(after_edits_in(&history, &at(2, "first job")), None);
    assert_eq!(after_edits_in(&history, &Origin::default()), None);
}
