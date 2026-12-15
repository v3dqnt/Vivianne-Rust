use super::*;

#[tokio::test]
async fn a_model_whose_window_is_unknown_is_condensed_at_a_safe_default_and_a_big_window_is_left_alone()
 {
    // About 120,000 tokens of conversation: over 80% of the default, a small share of a million.
    for (window, calls) in [(None, 2), (Some(1_000_000), 1)] {
        let provider = Scripted::new(vec![said("SUMMARY"), said("answer")]);
        let agent = Agent::new(provider.clone(), "m", None, toolbox());
        agent.set_context_window(window);
        let (tx, _rx) = unbounded_channel();
        let mut history = long_history(1_200);
        agent
            .run(&mut history, &tx, Thinking::default())
            .await
            .unwrap();
        assert_eq!(
            provider.seen.lock().unwrap().len(),
            calls,
            "window {window:?}"
        );
    }
}

#[tokio::test]
async fn work_that_was_changed_and_never_checked_is_not_finished_without_one_reminder() {
    let write = |id: &str| {
        ChatEvent::ToolCall(ToolCall {
            id: id.into(),
            name: "write".into(),
            args: json!({ "path": "n.txt", "content": "x" }),
        })
    };
    let dir = std::env::temp_dir().join(format!("viv-verify-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Writes, says it is done, is reminded once, says it is done again: two answers, then it stops.
    let provider = Scripted::new(vec![
        vec![write("w"), ChatEvent::Done],
        said("done"),
        said("done, unchecked"),
    ]);
    let mut tools = Toolbox::new(&dir);
    tools.add(Writer(dir.clone()));
    let agent = Agent::new(provider.clone(), "m", None, tools);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("change it");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert_eq!(provider.calls(), 3);
    assert_eq!(
        history
            .iter()
            .filter(|m| m.text.contains("did not check them"))
            .count(),
        1
    );
    // Nothing changed: nothing to remind of.
    let plain = Scripted::new(vec![said("done")]);
    let agent = Agent::new(plain.clone(), "m", None, toolbox());
    let mut history = user("just answer");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert_eq!(plain.calls(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_condensing_that_failed_is_not_asked_for_again_at_every_step() {
    // Two empty answers: both tries of the first attempt. Then the model's own answers.
    let provider = Scripted::new(vec![said(""), said(""), said("one"), said("two")]);
    let agent = Agent::new(provider.clone(), "m", None, toolbox());
    agent.set_context_window(Some(1_000));
    let (tx, _rx) = unbounded_channel();
    let mut history = long_history(9);
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert_eq!(provider.calls(), 3, "two tries to condense, one answer");
    history.push(Message::new(Role::User, "again"));
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert_eq!(
        provider.calls(),
        4,
        "this time it went straight to the answer"
    );
}

#[tokio::test]
async fn what_is_condensed_away_is_handed_on_with_its_summary() {
    let provider = Scripted::new(vec![said("SUMMARY"), said("answer")]);
    let handed: Arc<std::sync::Mutex<Vec<(usize, String)>>> = Arc::default();
    let seen = handed.clone();
    let agent = Agent::new(provider, "m", None, toolbox()).with_condensed(crate::Condensed::new(
        move |dropped, summary| {
            seen.lock()
                .unwrap()
                .push((dropped.len(), summary.to_owned()));
        },
    ));
    agent.set_context_window(Some(1_000));
    let (tx, _rx) = unbounded_channel();
    let mut history = long_history(9);
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    let handed = handed.lock().unwrap();
    assert_eq!(handed.len(), 1);
    assert!(handed[0].0 > 0, "the messages that left the conversation");
    assert!(handed[0].1.contains("SUMMARY"));
}

#[tokio::test]
async fn a_conversation_that_fills_the_window_is_condensed_before_the_next_call() {
    let provider = Scripted::new(vec![said("SUMMARY"), said("answer")]);
    let agent = Agent::new(provider.clone(), "m", None, toolbox());
    agent.set_context_window(Some(1_000));
    let (tx, rx) = unbounded_channel();
    let mut history = long_history(9);
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    drop(tx);
    let seen = provider.seen.lock().unwrap();
    assert_eq!(seen.len(), 2, "one call to summarise, one to answer");
    assert_eq!(seen[0].system.as_deref(), Some(compact::INSTRUCTION));
    assert!(
        seen[1].messages[0].text.starts_with(compact::OPEN)
            && seen[1].messages[0].text.contains("SUMMARY")
    );
    assert!(
        seen[1].messages.len() < 9,
        "the older messages are gone from what is sent"
    );
    assert!(matches!(history.last(), Some(m) if m.text == "answer"));
    assert!(
        futures::executor::block_on(drain(rx))
            .iter()
            .any(|e| matches!(e, AgentEvent::Compacted { .. }))
    );
}

#[tokio::test]
async fn a_request_the_provider_says_is_too_large_is_condensed_and_asked_again_once() {
    let provider = Scripted::named(
        "scripted",
        vec![
            Reply::Refuse("400: maximum context length is 8192 tokens"),
            Reply::Events(said("SUMMARY")),
            Reply::Events(said("answer")),
        ],
    );
    let agent = Agent::new(provider.clone(), "m", None, toolbox());
    let (tx, _rx) = unbounded_channel();
    let mut history = long_history(9);
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert_eq!(provider.calls(), 3);
    assert!(matches!(history.last(), Some(m) if m.text == "answer"));
}

#[tokio::test]
async fn a_history_with_an_unanswered_call_is_repaired_before_it_is_sent() {
    let provider = Scripted::new(vec![said("ok")]);
    let agent = Agent::new(provider.clone(), "m", None, toolbox());
    let (tx, _rx) = unbounded_channel();
    let mut history = vec![
        Message::new(Role::User, "go"),
        Message::assistant(
            "",
            vec![ToolCall {
                id: "c".into(),
                name: "echo".into(),
                args: json!({}),
            }],
        ),
        Message::new(Role::User, "hello?"),
    ];
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    let sent = &provider.seen.lock().unwrap()[0].messages;
    assert_eq!(
        sent[2].tool_call_id.as_deref(),
        Some("c"),
        "the call has an answer right after it"
    );
}

#[tokio::test]
async fn standing_context_is_asked_for_at_the_start_of_a_run_and_joins_the_system_prompt() {
    let provider = Scripted::new(vec![vec![ChatEvent::Done]]);
    let agent = Agent::new(
        provider.clone(),
        "m",
        Some("Be brief.".to_owned()),
        toolbox(),
    )
    .with_context(ContextSource::new(|| {
        Box::pin(async { Some("<core_memory>prefers tabs</core_memory>".to_owned()) })
    }));
    let (tx, _rx) = unbounded_channel();
    agent
        .run(&mut user("x"), &tx, Thinking::default())
        .await
        .unwrap();
    let system = provider.seen.lock().unwrap()[0].system.clone().unwrap();
    assert!(system.starts_with("Be brief.") && system.contains("prefers tabs"));
}

#[tokio::test]
async fn a_title_comes_from_the_model_and_is_none_when_it_does_not_answer_with_one() {
    let agent = Agent::new(
        Scripted::new(vec![said("\"Fix login timeout\".")]),
        "m",
        None,
        toolbox(),
    );
    assert_eq!(
        agent.title("my login times out").await.as_deref(),
        Some("Fix login timeout")
    );
    let agent = Agent::new(
        Scripted::new(vec![said(&"word ".repeat(30))]),
        "m",
        None,
        toolbox(),
    );
    assert_eq!(agent.title("x").await, None);
}

#[test]
fn calls_with_no_id_or_a_repeated_id_get_their_own() {
    let call = |id: &str| ToolCall {
        id: id.into(),
        name: "read".into(),
        args: json!({}),
    };
    let ids: Vec<_> = unique_ids(vec![call(""), call("a"), call("a"), call("")], 7)
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(ids, ["call_7_0", "a", "call_7_2", "call_7_3"]);
}

#[test]
fn the_breakdown_follows_the_mode_because_withheld_tools_leave_the_window() {
    let agent = Agent::new(
        Scripted::new(vec![]),
        "m",
        Some("Be brief.".to_owned()),
        Toolbox::coding(std::path::Path::new(".")),
    );
    let all = agent.breakdown(&[]);
    agent.set_mode(Mode::Plan);
    let plan = agent.breakdown(&[]);
    assert!(plan.tools > 0 && plan.tools < all.tools, "{all:?} {plan:?}");
    assert!(
        plan.system > all.system,
        "the mode's instruction is part of the system prompt"
    );
}
