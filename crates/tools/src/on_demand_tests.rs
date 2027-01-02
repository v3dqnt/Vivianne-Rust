use super::*;

fn named(names: &[&str]) -> Vec<ToolDef> {
    let mut all: Vec<ToolDef> = names
        .iter()
        .map(|name| ToolDef {
            name: (*name).to_owned(),
            description: String::new(),
            parameters: json!({}),
        })
        .collect();
    let own = MoreTools(OnDemand::default()).definition().unwrap();
    all.push(ToolDef {
        name: NAME.to_owned(),
        description: own["description"].as_str().unwrap().to_owned(),
        parameters: own["parameters"].clone(),
    });
    all
}

fn names(tools: &[ToolDef]) -> Vec<&str> {
    tools.iter().map(|tool| tool.name.as_str()).collect()
}

#[test]
fn a_group_is_named_but_not_shown_until_it_is_opened() {
    let state = OnDemand::default();
    let all = named(&["read", "terminal_open", "mcp__mine__search"]);
    let before = shown(&state, true, all.clone());
    assert_eq!(names(&before), ["read", "mcp__mine__search", NAME]);
    let more = before.last().unwrap();
    assert!(more.description.contains("terminals:") && !more.description.contains("schedule:"));
    assert_eq!(
        more.parameters["properties"]["group"]["enum"],
        json!(["terminals"])
    );
    assert!(state.open("terminals") && !state.open("nothing"));
    let after = shown(&state, true, all);
    assert!(names(&after).contains(&"terminal_open"));
    assert_eq!(
        after.last().unwrap().description,
        more.description,
        "the text does not move"
    );
}

#[test]
fn using_a_tool_opens_its_group_and_starting_a_subagent_opens_what_collects_it() {
    let state = OnDemand::default();
    state.used("read", &json!({}));
    assert!(state.hides("task_output") && state.hides("lsp_edit"));
    state.used("task", &json!({}));
    state.used("lsp_edit", &json!({}));
    assert!(!state.hides("task_output") && !state.hides("team_task_list"));
    assert!(!state.hides("debug") && state.hides("schedule_create"));
    state.used(NAME, &json!({"group": "schedule"}));
    assert!(!state.hides("schedule_create"));
}

#[test]
fn without_the_tool_nothing_is_hidden_and_without_groups_the_tool_is_not_offered() {
    let state = OnDemand::default();
    let mut all = named(&["read", "terminal_open"]);
    all.pop();
    assert_eq!(names(&shown(&state, true, all)), ["read", "terminal_open"]);
    assert_eq!(names(&shown(&state, true, named(&["read"]))), ["read"]);
}

#[tokio::test]
async fn a_wrong_group_is_answered_with_the_right_names() {
    let tool = MoreTools(OnDemand::default());
    let wrong = tool.execute(&json!({"group": "x"}), "").await;
    assert!(wrong.is_error && wrong.content.contains("terminals"));
    assert!(
        !tool
            .execute(&json!({"group": "browser"}), "")
            .await
            .is_error
    );
    assert!(!tool.0.hides("mcp__browser__agent_browser_open"));
}

#[test]
fn the_lean_profile_is_the_shell_and_little_else_unless_the_shell_must_ask() {
    let state = OnDemand::default();
    state.set_profile(Profile::Lean);
    let all = named(&[
        "shell",
        "read",
        "edit",
        "skill",
        "ask",
        "present",
        "terminal_open",
    ]);
    assert_eq!(
        names(&shown(&state, true, all.clone())),
        ["shell", "skill", "ask", NAME]
    );
    let asking = shown(&state, false, all.clone());
    assert_eq!(
        names(&asking),
        ["shell", "read", "edit", "skill", "ask", NAME]
    );
    assert!(!asking.last().unwrap().description.contains("files:"));
    assert!(state.open("files"));
    assert!(names(&shown(&state, true, all)).contains(&"edit"));
}

#[test]
fn the_full_profile_shows_everything_and_offers_nothing_more() {
    let state = OnDemand::default();
    state.set_profile(Profile::Full);
    assert_eq!(
        names(&shown(&state, true, named(&["read", "terminal_open"]))),
        ["read", "terminal_open"]
    );
    assert_eq!(Profile::parse("nonsense"), Profile::Standard);
    for profile in [Profile::Lean, Profile::Standard, Profile::Full] {
        assert_eq!(Profile::parse(profile.id()), profile);
    }
}
