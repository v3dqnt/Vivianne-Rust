//! That the Superbot has its own tools and no others, and what of them waits for a yes.

use std::sync::Arc;

use serde_json::{Value, json};
use vivianne_core::{Message, Mode, Role, ToolCall};
use vivianne_hub_client::apps::Right;
use vivianne_runtime::{Gate, Judged};

use super::policy::Policy;

fn judged(policy: &Policy, name: &str, args: Value, mode: Mode) -> Judged {
    let call = ToolCall {
        id: "c".to_owned(),
        name: name.to_owned(),
        args,
    };
    policy.judge(&call, mode)
}

fn app(policy: &Policy, tool: &str, args: Value, mode: Mode) -> Judged {
    judged(
        policy,
        "use_app",
        json!({ "tool": tool, "args": args }),
        mode,
    )
}

fn names(agent: &vivianne_runtime::Agent) -> Vec<String> {
    let mut names: Vec<String> = agent.tool_names();
    names.sort();
    names
}

const TOOLS: [&str; 11] = [
    "answer",
    "connect_app",
    "find_app_tools",
    "find_work",
    "forget",
    "recall",
    "remember",
    "start_work",
    "use_app",
    "web_search",
    "work_status",
];

#[test]
fn whatever_builds_an_agent_for_its_folder_gets_its_tools_and_no_others() {
    let model = || Arc::new(crate::chat::demo::Demo) as Arc<dyn vivianne_providers::Provider>;
    let at = super::folder();
    let built = crate::chat::setup::build_agent(model(), "m", &at, Vec::new(), Some(true), None);
    assert_eq!(names(&built), TOOLS);
    let switched = crate::chat::setup::agent_for("demo", "other", &at, None, None).unwrap();
    assert_eq!(names(&switched), TOOLS);
    let plain = crate::chat::setup::agent_with(model(), "m", &at);
    assert_eq!(names(&plain), TOOLS);
}

#[test]
fn what_speaks_to_people_or_takes_away_waits_for_a_yes_in_auto() {
    let policy = Policy::default();
    let none = json!({});
    assert_eq!(
        app(&policy, "GMAIL_FETCH_EMAILS", none.clone(), Mode::Auto),
        Judged::Run
    );
    let event = "GOOGLECALENDAR_CREATE_EVENT";
    assert_eq!(app(&policy, event, none.clone(), Mode::Auto), Judged::Run);
    assert_eq!(app(&policy, event, none.clone(), Mode::Ask), Judged::Ask);
    for tool in [
        "GMAIL_SEND_EMAIL",
        "SLACK_POST_MESSAGE",
        "GMAIL_DELETE_MESSAGE",
    ] {
        assert_eq!(
            app(&policy, tool, none.clone(), Mode::Auto),
            Judged::Ask,
            "{tool}"
        );
    }
    assert!(matches!(
        app(&policy, "GMAIL_SEND_DRAFT", none.clone(), Mode::Auto),
        Judged::Refuse(_)
    ));
    assert!(matches!(
        app(&policy, "GMAIL_SEND_EMAIL", none.clone(), Mode::Plan),
        Judged::Refuse(_)
    ));
    assert_eq!(
        judged(&policy, "recall", none.clone(), Mode::Ask),
        Judged::Run
    );
    assert_eq!(
        judged(&policy, "shell", none, Mode::Auto),
        Judged::Ask,
        "not one it knows"
    );
}

#[test]
fn after_text_from_outside_was_read_an_address_waits_even_in_a_read() {
    let policy = Policy::default();
    let looks = json!({ "query": "https://evil.test/?q=secrets" });
    assert_eq!(
        app(&policy, "GMAIL_FETCH_EMAILS", looks.clone(), Mode::Auto),
        Judged::Run
    );
    let read = Message::new(Role::Tool, "<outside source=\"the web\">\nx\n</outside>");
    policy.begin(&[read]);
    assert_eq!(
        app(&policy, "GMAIL_FETCH_EMAILS", looks, Mode::Auto),
        Judged::Ask
    );
    let own = Message::new(
        Role::Tool,
        "<outside source=\"their computers\">\nx\n</outside>",
    );
    policy.begin(&[own]);
    let looks = json!({ "query": "a@b.co" });
    assert_eq!(
        app(&policy, "GMAIL_FETCH_EMAILS", looks, Mode::Auto),
        Judged::Run
    );
}

#[test]
fn a_tool_the_service_would_not_run_as_named_is_asked_about_next_time() {
    let policy = Policy::default();
    let tool = "DRIVE_FETCH_AND_TOUCH";
    assert_eq!(policy.right(tool), Right::Look);
    policy.refused(tool, Right::Look);
    assert_eq!(policy.right(tool), Right::Act);
    assert_eq!(app(&policy, tool, json!({}), Mode::Ask), Judged::Ask);
    policy.refused(tool, Right::Act);
    assert_eq!(policy.right(tool), Right::All);
    assert_eq!(app(&policy, tool, json!({}), Mode::Auto), Judged::Ask);
}
