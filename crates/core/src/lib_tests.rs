//! Tests for `lib.rs`.

use super::*;

#[test]
fn plain_message_round_trips_through_json() {
    let m = Message::new(Role::Assistant, "hi");
    let json = serde_json::to_string(&m).unwrap();
    assert_eq!(json, r#"{"role":"assistant","text":"hi"}"#);
    assert_eq!(serde_json::from_str::<Message>(&json).unwrap(), m);
}

#[test]
fn tool_result_carries_the_call_id() {
    let m = Message::tool_result("c1", "ok");
    assert_eq!(m.role, Role::Tool);
    assert_eq!(m.tool_call_id.as_deref(), Some("c1"));
}

#[test]
fn a_recorded_outcome_beats_how_the_text_starts() {
    let read_of_a_log =
        Message::tool_result("c", "error: disk full (a line of the file)").failing(false);
    assert!(!read_of_a_log.failed());
    assert!(
        Message::tool_result("c", "error: no such file")
            .failing(true)
            .failed()
    );
    // Older threads carry no record: the text's start decides.
    assert!(Message::tool_result("c", "error: no such file").failed());
    assert!(!Message::tool_result("c", "fine").failed());
}

#[test]
fn thinking_names_its_effort_and_defaults_to_medium() {
    assert_eq!(Thinking::default(), Thinking::Medium);
    let efforts: Vec<_> = Thinking::ALL.iter().map(|t| t.effort()).collect();
    assert_eq!(efforts, [None, Some("low"), Some("medium"), Some("high")]);
}

#[test]
fn plan_withholds_what_changes_things_and_ask_asks_before_it_and_unknown_tools_count_as_changing() {
    for tool in [
        "write",
        "edit",
        "lsp_edit",
        "repo_clone",
        "shell",
        "a_tool_added_next_year",
    ] {
        assert!(
            !Mode::Plan.allows(tool) && Mode::Auto.allows(tool) && Mode::Ask.allows(tool),
            "{tool}"
        );
        assert!(
            Mode::Ask.needs_approval(tool) && !Mode::Auto.needs_approval(tool),
            "{tool}"
        );
    }
    assert!(Mode::Plan.allows("read") && !Mode::Ask.needs_approval("grep"));
    // The desktop: looking is free, doing asks, and Plan refuses everything but looking.
    let (snap, click, shot) = (
        "mcp__computer__desktop_snapshot",
        "mcp__computer__desktop_click",
        "mcp__computer__desktop_screenshot",
    );
    assert!(Mode::Plan.allows(snap) && !Mode::Ask.needs_approval(snap));
    for acting in [
        click,
        shot,
        "mcp__computer__desktop_clipboard_get",
        "mcp__computer__desktop_batch",
        "mcp__computer__desktop_new_next_year",
    ] {
        assert!(
            !Mode::Plan.allows(acting)
                && Mode::Ask.needs_approval(acting)
                && !Mode::Auto.needs_approval(acting),
            "{acting}"
        );
    }
    // The browser: reading the open page is free; opening one, clicking and typing ask.
    let page = |t: &str| format!("{BROWSER_PREFIX}{t}");
    assert!(Mode::Plan.allows(&page("snapshot")) && !Mode::Ask.needs_approval(&page("get_text")));
    for acting in [
        "open",
        "read",
        "click",
        "fill",
        "eval",
        "cookies_get",
        "a_tool_added_next_year",
    ] {
        let name = page(acting);
        assert!(
            !Mode::Plan.allows(&name) && Mode::Ask.needs_approval(&name),
            "{acting}"
        );
    }
    assert!(browser_navigates(&page("open")) && !browser_navigates(&page("click")));
    assert!(
        returns_desktop_content(&page("get_text"))
            && !is_look_only("mcp__other__agent_browser_snapshot")
    );
    // Another server's tool with a similar name is not the desktop.
    assert!(!is_look_only("mcp__other__desktop_snapshot"));
    assert!(
        returns_desktop_content(snap)
            && returns_desktop_content(shot)
            && !returns_desktop_content(click)
            && !returns_desktop_content("read")
    );
    // Every mode says what it means for the model; Auto, which asks nobody, says to ask the person itself.
    assert!(Mode::Plan.prompt_section().is_some() && Mode::Ask.prompt_section().is_some());
    assert!(
        Mode::Auto
            .prompt_section()
            .is_some_and(|s| s.contains("ask them yourself"))
    );
}

#[test]
fn thread_id_serializes_as_plain_string() {
    let id = ThreadId("t1".into());
    assert_eq!(serde_json::to_string(&id).unwrap(), r#""t1""#);
}
