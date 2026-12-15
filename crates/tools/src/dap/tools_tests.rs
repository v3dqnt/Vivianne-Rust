//! Tests for `tools.rs`.

use super::*;
use serde_json::json;

fn frame(id: i64, name: &str, path: Option<&str>, line: i64) -> Frame {
    Frame { id, name: name.into(), path: path.map(String::from), line, column: 4, ip: None }
}

#[test]
fn a_stop_says_why_where_and_which_frame_to_use() {
    let stop = Stop { thread_id: 2, reason: "breakpoint".into(), text: Some("Breakpoint 1".into()), frame: Some(frame(100, "work", Some("/w/a.py"), 3)) };
    assert_eq!(render_stop(&stop), "Stopped: breakpoint (Breakpoint 1), in work at /w/a.py:3:4 (frame 100, thread 2).");
    let bare = Stop { thread_id: 1, reason: "entry".into(), text: None, frame: None };
    assert_eq!(render_stop(&bare), "Stopped: entry (thread 1).");
    let no_source = Stop { thread_id: 1, reason: "step".into(), text: None, frame: Some(frame(1, "f", None, 9)) };
    assert!(render_stop(&no_source).contains("<no source>:9"));
}

#[test]
fn what_a_wait_found_is_said_plainly_and_a_timeout_is_never_a_stop() {
    let still = render_outcome(&Outcome::StillRunning, "Continue");
    assert!(still.contains("still running") && !still.contains("Stopped"), "{still}");
    assert_eq!(render_outcome(&Outcome::Exited { code: Some(2) }, "Continue"), "Continue: the program ended with exit code 2.");
    assert_eq!(render_outcome(&Outcome::Exited { code: None }, "Step in"), "Step in: the program ended.");
}

#[test]
fn breakpoints_say_whether_the_adapter_has_placed_them() {
    let list = vec![
        Breakpoint { id: Some(1), verified: true, ..Breakpoint::new(3, None) },
        Breakpoint { id: Some(2), message: Some("not loaded yet".into()), ..Breakpoint::new(8, Some("x > 1".into())) },
        Breakpoint { id: Some(3), verified: true, actual_line: Some(14), ..Breakpoint::new(12, None) },
    ];
    let out = render_breakpoints("/w/a.py", &list);
    assert!(out.contains("- line 3 [verified]") && out.contains("- line 8 if x > 1 [pending: not loaded yet]") && out.contains("line 12 [verified, now at line 14]"), "{out}");
    assert_eq!(render_breakpoints("/w/a.py", &[]), "No breakpoints in /w/a.py.");
}

#[test]
fn variables_show_type_and_how_to_open_them_and_say_when_there_may_be_more() {
    let vars = vec![
        Variable { name: "x".into(), value: "42".into(), kind: Some("int".into()), reference: 0 },
        Variable { name: "d".into(), value: "{...}".into(), kind: None, reference: 9 },
    ];
    let out = render_variables(&vars, 100);
    assert!(out.contains("- x = 42 (int)") && out.contains("- d = {...} [variable_ref 9]") && !out.contains("more"), "{out}");
    assert!(render_variables(&vars, 2).contains("ask for more"), "a full page may have more behind it");
    assert_eq!(render_variables(&[], 100), "No variables.");
    assert!(render_scopes(&[Scope { name: "Globals".into(), reference: 6, expensive: true }]).contains("expensive"));
}

#[test]
fn a_wait_is_between_five_seconds_and_five_minutes() {
    assert_eq!(wait_of(&json!({})), Duration::from_secs(30));
    assert_eq!(wait_of(&json!({ "timeout": 1 })), Duration::from_secs(5));
    assert_eq!(wait_of(&json!({ "timeout": 99999 })), Duration::from_secs(300));
}

#[test]
fn breakpoints_given_to_a_launch_are_checked_and_made_absolute() {
    let args = json!({ "breakpoints": [{ "file": "/w/a.py", "line": 3 }, { "file": "/w/b.py", "line": 7, "condition": "n == 2" }] });
    let list = launch_breakpoints(&args, "/w").unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!((list[1].1, list[1].2.as_deref()), (7, Some("n == 2")));
    assert!(launch_breakpoints(&json!({ "breakpoints": [{ "file": "a.py", "line": 0 }] }), "/w").is_err());
    assert!(launch_breakpoints(&json!({ "breakpoints": [{ "line": 3 }] }), "/w").is_err());
    assert!(launch_breakpoints(&json!({}), "/w").unwrap().is_empty());
}

#[tokio::test]
async fn with_no_session_the_tools_say_how_to_start_one_and_unknown_actions_are_refused() {
    let thread = "debug-tool-test-no-session";
    assert_eq!(read(&json!({}), thread).await.unwrap(), "No debug session in this thread.");
    assert!(read(&json!({ "action": "stack_trace" }), thread).await.unwrap_err().contains("debug_run action launch"));
    assert!(read(&json!({ "action": "nope" }), thread).await.unwrap_err().contains("unknown debug action"));
    assert!(run(&json!({ "action": "continue" }), thread, "/w", None).await.unwrap_err().contains("no debug session"));
    assert!(run(&json!({ "action": "launch" }), thread, "/w", None).await.unwrap_err().contains("'program' is required"));
    assert_eq!(run(&json!({ "action": "terminate" }), thread, "/w", None).await.unwrap(), "There was no debug session to end.");
    assert!(run(&json!({}), thread, "/w", None).await.unwrap_err().contains("'action' is required"));
}

#[test]
fn memory_is_a_hex_dump_with_an_ascii_column_and_says_what_was_unreadable() {
    let out = render_memory("0x1000", b"Hello, world!\x00\x01ABC", 4);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "18 byte(s) at 0x1000:");
    assert!(lines[1].starts_with("+0000  48 65 6c 6c 6f 2c 20 77 6f 72 6c 64 21 00 01 41") && lines[1].ends_with("Hello, world!..A"), "{}", lines[1]);
    assert!(lines[2].starts_with("+0010  42 43") && lines[2].ends_with("BC"), "{}", lines[2]);
    assert_eq!(lines[3], "[4 more byte(s) were unreadable]");
    assert_eq!(render_memory("0x0", &[], 8), "No bytes could be read at 0x0 (8 unreadable).");
}

#[test]
fn instructions_line_up_and_name_their_symbol_and_source() {
    let list = vec![
        Instruction { address: "0x401000".into(), bytes: Some("55".into()), text: "push rbp".into(), symbol: Some("main".into()), location: Some("/w/a.c:3".into()) },
        Instruction { address: "0x401001".into(), bytes: None, text: "mov rbp, rsp".into(), symbol: None, location: None },
    ];
    let out = render_instructions(&list);
    assert_eq!(out.lines().next().unwrap(), "0x401000  55  push rbp  <main>  [/w/a.c:3]");
    assert_eq!(out.lines().nth(1).unwrap(), "0x401001  mov rbp, rsp");
}

#[test]
fn the_other_breakpoint_kinds_and_modules_render_their_state() {
    let log = Breakpoint { log_message: Some("x={x}".into()), hit_condition: Some("> 2".into()), verified: true, ..Breakpoint::new(7, None) };
    assert_eq!(render_breakpoints("/w/a.py", &[log]), "Breakpoints in /w/a.py:\n- line 7 on hit > 2 logging \"x={x}\" [verified]");
    let ib = InstructionBreakpoint { reference: "0x10".into(), offset: Some(4), condition: None, hit_condition: None, id: None, verified: false, message: Some("no code there".into()) };
    assert_eq!(render_instruction_breakpoints(&[ib]), "Instruction breakpoints:\n- 0x10 + 4 [pending: no code there]");
    let db = DataBreakpoint { data_id: "d-1".into(), access_type: Some("readWrite".into()), condition: None, hit_condition: None, id: None, verified: true, message: None };
    assert_eq!(render_data_breakpoints(&[db]), "Data breakpoints:\n- d-1 (readWrite) [verified]");
    assert!(render_data_info(&DataInfo { data_id: None, description: "a register".into(), access_types: vec![] }).starts_with("This cannot be watched: a register"));
    let m = vec![Module { id: "1".into(), name: "libc".into(), path: Some("/lib/libc.so".into()) }];
    assert!(render_modules(&m, 5, 0).contains("[1 of 5 shown"), "a partial page says so");
    assert!(!render_modules(&m, 1, 0).contains("shown"));
}

#[test]
fn steps_carry_their_granularity() {
    let o = step_opts(&json!({ "granularity": "instruction", "single_thread": true }));
    assert_eq!((o.granularity.as_deref(), o.single_thread), (Some("instruction"), true));
    let none = step_opts(&json!({}));
    assert_eq!((none.granularity, none.single_thread), (None, false));
}
