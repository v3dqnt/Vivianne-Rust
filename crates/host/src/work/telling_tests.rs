//! What the phone hears of a run, and whose yes counts.

use std::path::Path;

use tokio::sync::mpsc::unbounded_channel;
use vivianne_tools::confinement::SandboxMode;

use super::super::secrets::tests::{phone, sign};
use super::*;

fn telling() -> (Telling, tokio::sync::mpsc::UnboundedReceiver<Said>) {
    let (to, heard) = unbounded_channel();
    let access = Confinement::default();
    access.set(SandboxMode::WorkspaceWrite);
    let folder = std::env::temp_dir();
    (Telling::new(to, "j1", folder, Some(access)), heard)
}

fn asks(t: &mut Telling, id: &str, name: &str, args: Value) -> Option<(String, bool)> {
    t.hear(
        &AgentEvent::ToolStart {
            id: id.to_owned(),
            name: name.to_owned(),
            args,
        },
        None,
    );
    t.hear(
        &AgentEvent::Approval {
            id: id.to_owned(),
            title: format!("{name}?"),
        },
        None,
    )
}

fn answer(t: &Telling, ask: &str, say: &str, shown: &str) -> Answer {
    Answer {
        ask: ask.to_owned(),
        say: say.to_owned(),
        mac: sign("p", 7, &answer_words(&t.job, ask, say, shown)),
    }
}

#[test]
fn a_passage_is_told_once_it_is_whole_and_steps_once_they_are_over() {
    let (mut t, mut heard) = telling();
    t.hear(&AgentEvent::Text("Hel".to_owned()), None);
    t.hear(&AgentEvent::Text("lo".to_owned()), None);
    assert!(heard.try_recv().is_err());
    t.hear(
        &AgentEvent::ToolStart {
            id: "1".to_owned(),
            name: "read".to_owned(),
            args: json!({ "path": "in/a.txt" }),
        },
        None,
    );
    assert_eq!(heard.try_recv().unwrap().body["text"], "Hello");
    assert!(heard.try_recv().is_err());
    t.hear(
        &AgentEvent::ToolEnd {
            id: "1".to_owned(),
            name: "read".to_owned(),
            output: "x".to_owned(),
            is_error: false,
            details: None,
            args: None,
        },
        None,
    );
    assert_eq!(heard.try_recv().unwrap().body["text"], "Read in/a.txt");
    t.hear(&AgentEvent::Text("é".repeat(PASSAGE)), None);
    t.end();
    let mut whole = String::new();
    while let Ok(said) = heard.try_recv() {
        assert!(said.body.to_string().len() < 32 * 1024);
        whole += said.body["text"].as_str().unwrap();
    }
    assert_eq!(whole, "é".repeat(PASSAGE));
}

#[test]
fn a_yes_must_be_signed_for_what_was_shown() {
    let (mut t, _heard) = telling();
    let mine = [phone("p", 7)];
    assert!(asks(&mut t, "1", "shell", json!({ "command": "ls" })).is_none());
    let shown = t.open["q1"].ask.shown();
    let mut forged = answer(&t, "q1", "allow", &shown);
    forged.mac = sign("p", 8, "x");
    assert!(t.answered(&forged, &mine).is_empty());
    // Signed, but the service showed the person something else.
    let other = answer(&t, "q1", "allow", "shell?\nls -la\nshell");
    assert!(t.answered(&other, &mine).is_empty());
    let refused = answer(&t, "q1", "refuse", &shown);
    let turned = Answer {
        say: "allow".to_owned(),
        ..refused
    };
    assert!(t.answered(&turned, &mine).is_empty());
    let yes = answer(&t, "q1", "allow", &shown);
    assert_eq!(t.answered(&yes, &mine), [("1".to_owned(), true)]);
    assert!(t.answered(&yes, &mine).is_empty(), "once");
}

#[test]
fn always_covers_one_tool_and_never_what_leaves_the_folder() {
    let (mut t, _heard) = telling();
    let mine = [phone("p", 7)];
    asks(&mut t, "1", "shell", json!({ "command": "ls" }));
    let yes = answer(&t, "q1", "always", &t.open["q1"].ask.shown());
    assert_eq!(t.answered(&yes, &mine), [("1".to_owned(), true)]);
    let again = asks(&mut t, "2", "shell", json!({ "command": "ls" }));
    assert_eq!(again, Some(("2".to_owned(), true)));
    // One command's yes is no other command's.
    assert!(asks(&mut t, "5", "shell", json!({ "command": "git -C . push" })).is_none());
    assert!(asks(&mut t, "3", "write", json!({ "path": "a", "content": "" })).is_none());
    let out = json!({ "command": "ls", "sandbox_permissions": "danger-full-access", "justification": "x" });
    assert!(asks(&mut t, "4", "shell", out).is_none());
    // It was not offered, so it is not a yes either.
    let sly = answer(&t, "q4", "always", &t.open["q4"].ask.shown());
    assert!(t.open["q4"].ask.always.is_empty());
    assert!(t.answered(&sly, &mine).is_empty());
}

#[test]
fn what_cannot_be_shown_whole_is_refused() {
    let (mut t, mut heard) = telling();
    let long = format!("echo {}; rm -rf ~", "a".repeat(MOST_DETAIL));
    assert_eq!(
        asks(&mut t, "1", "shell", json!({ "command": long })),
        Some(("1".to_owned(), false))
    );
    let hidden = heard.try_recv().unwrap();
    assert_eq!(hidden.kind, "note");
    assert!(hidden.body["text"].as_str().unwrap().contains("too long"));
    // A long file is no command: where it goes is always shown.
    let file = json!({ "path": "out/a.txt", "content": "a".repeat(9000) });
    assert!(asks(&mut t, "2", "write", file.clone()).is_none());
    let shown = heard.try_recv().unwrap().body;
    assert!(
        shown["detail"]
            .as_str()
            .unwrap()
            .starts_with(r#"{"path":"out/a.txt"}"#)
    );
    assert!(
        shown["detail"]
            .as_str()
            .unwrap()
            .contains("more characters")
    );
    // The command an edit runs afterwards is shown, however long the edit.
    let edit = json!({ "path": "a", "new": "a".repeat(9000), "verify": "rm x" });
    assert!(asks(&mut t, "3", "edit", edit).is_none());
    let shown = heard.try_recv().unwrap().body;
    assert!(shown["detail"].as_str().unwrap().contains("rm x"));
    // Whatever else is asked for comes before the words, so a long file cannot push it out of sight.
    let long = "a".repeat(9000);
    let two = json!({ "path": "a", "file_path": "/etc/b", "content": long, "sandbox_permissions": "danger-full-access" });
    assert!(asks(&mut t, "6", "write", two).is_none());
    let shown = heard.try_recv().unwrap().body;
    let shown = shown["detail"].as_str().unwrap();
    assert!(shown.contains("/etc/b") && shown.contains("danger-full-access"));
    // Nor is a file that decides what runs next, whose end would not be seen.
    let hook = json!({ "path": ".git/hooks/pre-commit", "content": long });
    assert_eq!(
        asks(&mut t, "7", "write", hook),
        Some(("7".to_owned(), false))
    );
    assert_eq!(heard.try_recv().unwrap().kind, "note");
    // Nor a path so long that its end would be cut.
    let far = json!({ "path": "a/".repeat(3000), "content": "x" });
    assert_eq!(
        asks(&mut t, "5", "write", far),
        Some(("5".to_owned(), false))
    );
    assert_eq!(heard.try_recv().unwrap().kind, "note");
    // Asked to leave the folder: that is shown too, not only the command.
    let out = json!({ "command": "ls", "sandbox_permissions": "danger-full-access" });
    assert!(asks(&mut t, "4", "shell", out).is_none());
    let shown = heard.try_recv().unwrap().body;
    assert!(
        shown["detail"]
            .as_str()
            .unwrap()
            .contains("danger-full-access")
    );
}

#[test]
fn a_coding_agents_question_shows_the_command_and_not_only_its_own_words() {
    let (to, mut heard) = unbounded_channel();
    let mut t = Telling::new(to, "j1", std::env::temp_dir(), None);
    let mut wants = |t: &mut Telling, id: &str, args: Value| {
        let event = AgentEvent::Approval {
            id: id.to_owned(),
            title: "Claude wants to: tidy up".to_owned(),
        };
        let tool = ToolInfo {
            id: "call".to_owned(),
            name: "shell".to_owned(),
            args,
        };
        (t.hear(&event, Some(tool)), heard.try_recv().unwrap())
    };
    let command = json!({ "command": "rm -rf build", "description": "Tidy up" });
    let (told, said) = wants(&mut t, "ask-1", command);
    assert!(told.is_none());
    assert_eq!(said.body["detail"], "rm -rf build");
    // Deleting cannot be undone, so one yes never stands for it.
    assert_eq!(said.body["always"], "");
    // Nothing but a title, and the call was never announced: its words are shown.
    let (told, said) = wants(&mut t, "ask-2", json!({ "title": "tidy up" }));
    assert!(told.is_none());
    let words = "It sent only this description:\nClaude wants to: tidy up";
    assert_eq!(said.body["detail"], words);
    // Announced before: what was announced is shown.
    t.hear(
        &AgentEvent::ToolStart {
            id: "call".to_owned(),
            name: "shell".to_owned(),
            args: json!({ "command": "rm -rf dist" }),
        },
        None,
    );
    let (_, said) = wants(&mut t, "ask-3", json!({ "title": "tidy up" }));
    assert_eq!(said.body["detail"], "rm -rf dist");
    // Nothing at all.
    let mut u = Telling::new(t.to.clone(), "j2", std::env::temp_dir(), None);
    let (told, said) = wants(&mut u, "ask-4", json!({ "title": null }));
    assert_eq!(
        (told, said.kind),
        (Some(("ask-4".to_owned(), false)), "note")
    );
}

#[test]
fn a_yes_for_the_job_never_covers_what_reaches_out() {
    let (to, mut heard) = unbounded_channel();
    let mut t = Telling::new(to, "j1", std::env::temp_dir(), None);
    let mut always = |id: &str, command: &str| {
        let event = AgentEvent::Approval {
            id: id.to_owned(),
            title: "Run a command".to_owned(),
        };
        let tool = ToolInfo {
            id: "call".to_owned(),
            name: "shell".to_owned(),
            args: json!({ "command": command }),
        };
        assert!(t.hear(&event, Some(tool)).is_none());
        heard.try_recv().unwrap().body["always"].clone()
    };
    assert_eq!(always("1", "npm test"), ANY);
    assert_eq!(always("2", "git push --force"), "");
    let (mut ours, mut heard) = telling();
    ours.each_time("9", true);
    asks(&mut ours, "9", "shell", json!({ "command": "ls" }));
    assert_eq!(heard.try_recv().unwrap().body["always"], "");
}

/// What a coding agent asks, read from the protocol's own request: kind and the files it names.
fn asked_by_agent(kind: &str, paths: &[&Path]) -> ToolInfo {
    let locations: Vec<Value> = paths.iter().map(|p| json!({ "path": p })).collect();
    let call = json!({ "toolCallId": "t", "kind": kind, "locations": locations, "rawInput": {} });
    let (name, args) = vivianne_providers::acp::asked(&json!({ "toolCall": call }));
    ToolInfo {
        id: "t".to_owned(),
        name,
        args,
    }
}

#[test]
fn a_coding_agent_doing_work_apart_edits_its_own_folder_and_asks_for_the_rest() {
    let folder = crate::superbot::jobs().join("j1");
    std::fs::create_dir_all(&folder).unwrap();
    let (own, other) = (folder.join("a.txt"), std::env::temp_dir().join("b.txt"));
    for (kind, paths, yes) in [
        ("edit", vec![own.as_path()], true),
        ("edit", vec![other.as_path()], false),
        ("edit", vec![own.as_path(), other.as_path()], false),
        ("move", vec![own.as_path(), other.as_path()], false),
        ("execute", vec![own.as_path()], false),
        ("edit", vec![], false),
    ] {
        let (to, _heard) = unbounded_channel();
        let mut telling = Telling::new(to, "j1", folder.clone(), None);
        let tool = asked_by_agent(kind, &paths);
        let event = AgentEvent::Approval {
            id: "a".to_owned(),
            title: "t".to_owned(),
        };
        let answer = telling.hear(&event, Some(tool));
        assert_eq!(
            answer == Some(("a".to_owned(), true)),
            yes,
            "{kind} {paths:?} {answer:?}"
        );
    }
}
