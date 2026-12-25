use std::collections::HashSet;

use serde_json::json;
use vivianne_core::{Message, Role, Timing, ToolCall};

use super::*;

fn call(id: &str, name: &str) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: name.into(),
        args: json!({ "path": id }),
    }
}

fn reply(calls: Vec<ToolCall>, at: u64) -> Message {
    Message::assistant("looking".to_owned(), calls)
        .at(at)
        .timed(Timing {
            first_token_ms: 200,
            decode_ms: 300,
            ..Timing::default()
        })
}

fn history() -> Vec<Message> {
    vec![
        Message::new(Role::User, "use sk-abcdefghij1234567890abcd").at(1_000),
        // Two reads overlap: neither has a time of its own. The shell call ran alone.
        reply(
            vec![call("a", "read"), call("b", "read"), call("c", "shell")],
            2_000,
        ),
        Message::tool_result("a", "one".to_owned()).at(2_900),
        Message::tool_result("b", "error: gone".to_owned()).at(2_900),
        Message::tool_result("c", "done".to_owned()).at(4_900),
        reply(vec![call("d", "shell")], 6_000),
        Message::new(Role::User, "and now").at(9_000),
    ]
}

#[test]
fn calls_are_paired_with_results_and_only_a_call_that_ran_alone_has_a_time() {
    let got = records(&history(), false);
    let seen: Vec<_> = got
        .iter()
        .map(|r| (r.kind, r.turn, r.step, r.took_ms, r.failed))
        .collect();
    assert_eq!(
        seen,
        [
            (Kind::User, 1, 0, None, false),
            (Kind::Assistant, 1, 1, Some(500), false),
            (Kind::Tool, 1, 1, None, false),
            (Kind::Tool, 1, 1, None, true),
            (Kind::Tool, 1, 1, Some(2_000), false),
            (Kind::Assistant, 1, 2, Some(500), false),
            (Kind::Tool, 1, 2, None, false),
            (Kind::User, 2, 0, None, false),
        ]
    );
    assert!(!got[6].running && records(&history(), true)[6].running);
}

#[test]
fn credentials_are_masked_wherever_they_would_be_drawn() {
    let first = &records(&history(), false)[0];
    assert!(first.summary.contains("sk-abcde*") && !first.input.contains("1234567890"));
}

#[test]
fn folding_hides_a_turns_records_and_a_search_looks_inside_them() {
    let all = records(&history(), false);
    let folded: HashSet<u32> = [1].into();
    assert_eq!(
        lines(&all, &folded, true, ""),
        [
            Line::Turn {
                turn: 1,
                records: 7
            },
            Line::Turn {
                turn: 2,
                records: 1
            },
            Line::Record(7)
        ]
    );
    assert_eq!(
        lines(&all, &folded, true, "GONE"),
        [
            Line::Turn {
                turn: 1,
                records: 7
            },
            Line::Record(3)
        ]
    );
    let without_calls = lines(&all, &HashSet::new(), false, "");
    assert!(
        without_calls
            .iter()
            .all(|l| !matches!(l, Line::Record(2..=4 | 6)))
    );
}

#[test]
fn the_timing_strip_places_what_has_a_start_and_a_length() {
    let all = records(&history(), false);
    let got = spans(&all, 1);
    assert_eq!(got.iter().map(|s| s.record).collect::<Vec<_>>(), [1, 4, 5]);
    assert!(got[0].start.abs() < f32::EPSILON);
    assert!((got[2].start + got[2].width - 1.0).abs() < 0.001);
    assert!(got[0].waited < got[0].width);
}

#[test]
fn an_idle_gap_between_turns_does_not_squeeze_the_strip() {
    let mut said = history();
    said.push(reply(Vec::new(), 3_600_000));
    let got = spans(&records(&said, false), 2);
    assert_eq!(got.len(), 1);
    assert!(
        (got[0].width - 1.0).abs() < 0.001,
        "the turn's own time fills it"
    );
}
