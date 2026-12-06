use vivianne_remote::catalog::SavedMachine;
use vivianne_remote::client::View;
use vivianne_remote::protocol::{
    AgentState, ClientMessage, PaneInfo, RunInfo, ThreadInfo, WireEvent,
};
use vivianne_remote::supervisor::Status;

use super::*;

fn view(status: Status) -> View {
    View {
        machine: SavedMachine {
            id: "m".to_owned(),
            label: "build box".to_owned(),
            target: "user@host".to_owned(),
            session: "viv".to_owned(),
            enabled: true,
        },
        status,
        message: String::new(),
        failure: None,
        server_version: "1.0".to_owned(),
        threads: vec![ThreadInfo {
            id: "a".to_owned(),
            title: "fix it".to_owned(),
            workspace: "/w".to_owned(),
            updated_at: 0,
        }],
        runs: vec![RunInfo {
            thread_id: "a".to_owned(),
            state: AgentState::Blocked,
        }],
        activity: Vec::new(),
        panes: vec![PaneInfo {
            id: "p1".to_owned(),
            workspace: "/w".to_owned(),
            command: None,
            agent: Some("claude".to_owned()),
            state: AgentState::Working,
            title: String::new(),
        }],
        frames: [(
            "p1".to_owned(),
            (vec!["$ ls".to_owned(), "src".to_owned()], (0, 0)),
        )]
        .into(),
        notice: None,
    }
}

fn said(id: &str, event: WireEvent) -> (String, WireEvent) {
    (id.to_owned(), event)
}

#[test]
fn a_machine_shows_its_threads_runs_and_terminals() {
    let mut view = view(Status::Online);
    view.activity = vec![
        said(
            "old",
            WireEvent::Text {
                text: "gone".to_owned(),
            },
        ),
        said(
            "a",
            WireEvent::Text {
                text: "looking".to_owned(),
            },
        ),
        said(
            "b",
            WireEvent::Text {
                text: "other".to_owned(),
            },
        ),
        said(
            "a",
            WireEvent::ToolStart {
                name: "grep".to_owned(),
                summary: "main".to_owned(),
            },
        ),
        said(
            "a",
            WireEvent::Approval {
                id: "q".to_owned(),
                title: "run tests?".to_owned(),
            },
        ),
    ];
    let machine = shown(&view);
    assert_eq!(machine.status, "Online, server 1.0");
    assert_eq!(machine.threads[0].state, "Waiting for you");
    // The two latest runs, newest first.
    assert_eq!(
        machine
            .runs
            .iter()
            .map(|r| r.thread_id.as_str())
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert_eq!(machine.runs[0].text, "looking\n[grep] main\n");
    assert_eq!(
        machine.runs[0].waiting.as_ref().map(|w| w.title.as_str()),
        Some("run tests?")
    );
    assert_eq!(machine.panes[0].state, "working");
    assert_eq!(machine.panes[0].screen, "$ ls\nsrc");
}

#[test]
fn a_machine_that_is_down_is_shown_as_last_seen_and_asks_nothing() {
    let mut view = view(Status::Reconnecting);
    view.activity = vec![said(
        "a",
        WireEvent::Approval {
            id: "q".to_owned(),
            title: "ok?".to_owned(),
        },
    )];
    let machine = shown(&view);
    assert!(machine.cached);
    assert_eq!(machine.threads[0].state, "Waiting for you · last seen");
    assert!(machine.runs[0].waiting.is_none());
}

#[test]
fn only_the_end_of_a_long_run_is_shown_and_a_finished_one_asks_nothing() {
    let mut view = view(Status::Online);
    view.activity = vec![
        said(
            "a",
            WireEvent::Text {
                text: "é".repeat(2000),
            },
        ),
        said(
            "a",
            WireEvent::Approval {
                id: "q".to_owned(),
                title: "ok?".to_owned(),
            },
        ),
        said("a", WireEvent::Done),
    ];
    let machine = shown(&view);
    assert_eq!(machine.runs[0].text.chars().count(), TAIL_CHARS);
    assert!(machine.runs[0].waiting.is_none());
}

#[test]
fn a_prompt_sends_the_key_first_and_only_when_there_is_one() {
    let chosen = || ("openai".to_owned(), "m".to_owned());
    let with = run_messages(chosen(), Some("k".to_owned()), "t", " /w ", " go ");
    assert!(matches!(with[0], ClientMessage::SessionCredential { .. }));
    assert!(
        matches!(&with[1], ClientMessage::RunPrompt { workspace, prompt, mode, .. }
        if workspace == "/w" && prompt == "go" && mode == "ask")
    );
    assert_eq!(run_messages(chosen(), None, "t", "/w", "go").len(), 1);
}

#[test]
fn nothing_is_sent_for_an_empty_prompt_or_to_a_machine_that_is_not_there() {
    assert_eq!(
        run_prompt("m", "/w", "  "),
        Err("Write what to ask first.".to_owned())
    );
    assert_eq!(close_pane("nobody", "p"), Err(OFFLINE.to_owned()));
    assert!(matches!(
        open_message("p", "/w", "  "),
        ClientMessage::PaneOpen { command: None, .. }
    ));
}
