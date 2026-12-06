//! What a tool row says, seen from the events of a turn. The frames are the Claude adapter's own, of 3 December
//! 2026: it announces a call with no input and a placeholder title, and says what the call is only after that.

use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::modes_tests::{SESSION, claude, open, start_with};
use super::turn::AcpEvent;

/// Runs a turn in which the agent sends `updates` about one call; the events about that call.
async fn rows(updates: Vec<Value>) -> Vec<AcpEvent> {
    let (conn, mut agent) = open(&claude()).await;
    let (tx, mut events) = mpsc::unbounded_channel();
    let turn = start_with(&conn, false, true, tx);
    let prompt = agent.recv().await;
    agent.answer(&prompt["id"], json!({})).await;
    for mut update in updates {
        update["sessionUpdate"] = json!("tool_call_update");
        update["toolCallId"] = json!("t1");
        agent.update(SESSION, update).await;
    }
    agent
        .update(
            SESSION,
            json!({ "sessionUpdate": "state_update", "state": "idle" }),
        )
        .await;
    assert!(turn.await.is_ok());
    std::iter::from_fn(|| events.try_recv().ok())
        .filter(|e| matches!(e, AcpEvent::ToolStart { .. } | AcpEvent::ToolEnd { .. }))
        .collect()
}

fn started(event: &AcpEvent) -> Option<(&str, &Value)> {
    match event {
        AcpEvent::ToolStart { name, args, .. } => Some((name, args)),
        _ => None,
    }
}

#[tokio::test]
async fn a_command_s_row_opens_with_the_command() {
    let events = rows(vec![
        json!({ "name": "Bash", "rawInput": {}, "status": "pending", "title": "Terminal", "kind": "execute" }),
        json!({ "rawInput": { "command": "mkdir shellmade" }, "title": "mkdir shellmade" }),
        json!({ "status": "completed" }),
    ])
    .await;
    assert_eq!(events.len(), 2, "{events:?}");
    let (name, args) = started(&events[0]).unwrap_or_default();
    assert_eq!(
        (name, &args["command"]),
        ("bash", &json!("mkdir shellmade"))
    );
    assert_eq!(args["title"], "mkdir shellmade");
}

#[tokio::test]
async fn a_file_s_row_opens_with_its_path_and_real_title() {
    let events = rows(vec![
        json!({ "name": "Write", "rawInput": {}, "status": "pending", "title": "Preparing file\u{2026}", "kind": "edit", "locations": [] }),
        json!({ "rawInput": { "file_path": "C:/w/framed.txt" }, "title": "Write framed.txt", "locations": [{ "path": "C:/w/framed.txt" }] }),
        json!({ "rawInput": { "file_path": "C:/w/framed.txt", "content": "hi" } }),
        json!({ "status": "failed" }),
    ])
    .await;
    assert_eq!(events.len(), 2, "{events:?}");
    let (_, args) = started(&events[0]).unwrap_or_default();
    assert_eq!(
        (&args["title"], &args["path"]),
        (&json!("Write framed.txt"), &json!("C:/w/framed.txt"))
    );
    // A later update that says nothing of the title keeps it.
    assert!(
        matches!(&events[1], AcpEvent::ToolEnd { args, .. } if args["title"] == "Write framed.txt" && args["content"] == "hi")
    );
}

#[tokio::test]
async fn a_call_that_never_has_any_input_still_gets_its_row() {
    for last in [Some(json!({ "status": "completed" })), None] {
        let mut updates = vec![
            json!({ "name": "ListThings", "rawInput": {}, "status": "pending", "title": "List things", "kind": "other" }),
        ];
        updates.extend(last);
        let events = rows(updates).await;
        assert_eq!(events.len(), 2, "{events:?}");
        assert_eq!(
            started(&events[0]).map(|(_, args)| &args["title"]),
            Some(&json!("List things"))
        );
    }
}

#[tokio::test]
async fn what_was_said_either_side_of_a_tool_call_does_not_run_together() {
    let (conn, mut agent) = open(&claude()).await;
    let (tx, _events) = mpsc::unbounded_channel();
    let turn = start_with(&conn, false, true, tx);
    let prompt = agent.recv().await;
    agent.answer(&prompt["id"], json!({})).await;
    let say = |text: &str| json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": text } });
    for update in [
        say("I'll check "),
        say("the note."),
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "kind": "read" }),
        say("Teal."),
        json!({ "sessionUpdate": "state_update", "state": "idle" }),
    ] {
        agent.update(SESSION, update).await;
    }
    let reply = turn.await.map(|end| end.reply).unwrap_or_default();
    assert_eq!(reply, "I'll check the note.\n\nTeal.");
}

const FILE: &str = "C:/w/framed.txt";

/// A file edit as both adapters send it: the diff comes while the call runs, and the end says nothing of it.
fn edit_frame() -> Value {
    let patch = [
        "diff --git a/framed.txt b/framed.txt",
        "--- a/framed.txt",
        "+++ b/framed.txt",
        "@@ -1,2 +1,2 @@",
        " kept",
        "-bye",
        "+hi",
        r"\ No newline at end of file",
        "",
    ]
    .join("\n");
    json!({ "kind": "edit", "title": "Editing files", "status": "in_progress", "content": [
        { "type": "diff", "changes": [{ "operation": "update", "path": FILE }], "patch": { "format": "git_patch", "text": patch } },
    ] })
}

#[tokio::test]
async fn a_file_edit_s_row_names_the_file_and_shows_the_change() {
    let events = rows(vec![edit_frame(), json!({ "status": "completed" })]).await;
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(
        started(&events[0]).map(|(_, args)| &args["path"]),
        Some(&json!(FILE))
    );
    let AcpEvent::ToolEnd {
        name, args, output, ..
    } = &events[1]
    else {
        panic!("{events:?}");
    };
    assert_eq!(
        (
            name.as_str(),
            &args["path"],
            &args["old_string"],
            &args["new_string"]
        ),
        (
            "edit",
            &json!(FILE),
            &json!(
                "kept
bye"
            ),
            &json!(
                "kept
hi"
            )
        )
    );
    assert_eq!(output, "Edited C:/w/framed.txt");
}

#[tokio::test]
async fn asking_about_an_edit_says_which_file() {
    let (conn, mut agent) = open(&claude()).await;
    let (tx, mut events) = mpsc::unbounded_channel();
    // Ask mode: the agent is put in it first.
    let turn = start_with(&conn, false, false, tx);
    let mode = agent.recv().await;
    agent.answer(&mode["id"], json!({})).await;
    let prompt = agent.recv().await;
    agent.answer(&prompt["id"], json!({})).await;
    agent
        .send(json!({ "jsonrpc": "2.0", "id": 5, "method": "session/request_permission", "params": {
            "sessionId": SESSION,
            "title": "Make edits?",
            "subject": { "type": "tool_call", "toolCall": { "toolCallId": "t1", "title": "Edit files", "kind": "edit", "locations": [{ "path": FILE }] } },
            "options": [{ "optionId": "yes", "kind": "allow_once" }],
        } }))
        .await;
    let asked = loop {
        match events.recv().await {
            Some(AcpEvent::Permission(request)) => break request,
            Some(_) => {}
            None => panic!("never asked"),
        }
    };
    assert!(
        asked.why.as_deref().is_some_and(|why| why.contains(FILE)),
        "{:?}",
        asked.why
    );
    assert_eq!(asked.tool.args["path"], FILE);
    asked.answer(true);
    assert_eq!(agent.recv().await["result"]["outcome"]["optionId"], "yes");
    agent
        .update(
            SESSION,
            json!({ "sessionUpdate": "state_update", "state": "idle" }),
        )
        .await;
    assert!(turn.await.is_ok());
}
