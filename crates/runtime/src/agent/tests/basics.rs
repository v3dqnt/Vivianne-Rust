use super::*;

#[tokio::test]
async fn tool_result_is_fed_back_and_the_loop_ends_on_plain_text() {
    let provider = Scripted::new(vec![
        vec![call("c1", "echo"), ChatEvent::Done],
        vec![ChatEvent::Text("all done".into()), ChatEvent::Done],
    ]);
    let (tx, rx) = unbounded_channel();
    let mut history = user("ping");

    agent(provider.clone())
        .run(&mut history, &tx, Thinking::Low)
        .await
        .unwrap();

    let roles: Vec<Role> = history.iter().map(|m| m.role).collect();
    assert_eq!(
        roles,
        [Role::User, Role::Assistant, Role::Tool, Role::Assistant]
    );
    assert_eq!(history[2].text, "pong");
    assert_eq!(history[2].tool_call_id.as_deref(), Some("c1"));
    assert_eq!(provider.seen.lock().unwrap()[1].messages.len(), 3);
    assert!(
        provider
            .seen
            .lock()
            .unwrap()
            .iter()
            .all(|r| r.thinking == Thinking::Low)
    );

    drop(tx);
    let seen = drain(rx).await;
    assert!(matches!(seen.first(), Some(AgentEvent::ToolStart { .. })));
    assert_eq!(seen.last(), Some(&AgentEvent::Done));
}

#[tokio::test]
async fn every_reply_the_loop_streamed_carries_how_long_it_took() {
    let provider = Scripted::new(vec![vec![ChatEvent::Text("hello".into()), ChatEvent::Done]]);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("ping");
    agent(provider)
        .run(&mut history, &tx, Thinking::Low)
        .await
        .unwrap();
    let reply = history
        .iter()
        .find(|m| m.role == Role::Assistant)
        .expect("a reply");
    let timing = reply.timing.expect("the reply was timed");
    assert!(
        timing.first_token_ms < 5_000 && timing.decode_ms < 5_000,
        "{timing:?}"
    );
    let json = serde_json::to_value(reply).expect("serializes");
    assert!(
        json["timing"]["first_token_ms"].is_u64(),
        "kept in the saved thread: {json}"
    );
    let user_json = serde_json::to_value(&history[0]).expect("serializes");
    assert!(
        user_json.get("timing").is_none(),
        "nothing is written where there is nothing to say"
    );
}

#[tokio::test]
async fn reasoning_is_passed_on_as_it_comes_and_stays_out_of_the_reply() {
    let provider = Scripted::new(vec![vec![
        ChatEvent::Thought("first".into()),
        ChatEvent::Text("an".into()),
        ChatEvent::Thought("second".into()),
        ChatEvent::Text("swer".into()),
        ChatEvent::Done,
    ]]);
    let (tx, rx) = unbounded_channel();
    let mut history = user("ping");
    agent(provider)
        .run(&mut history, &tx, Thinking::Low)
        .await
        .unwrap();
    drop(tx);
    let said: Vec<_> = drain(rx)
        .await
        .into_iter()
        .filter(|e| matches!(e, AgentEvent::Thought(_) | AgentEvent::Text(_)))
        .collect();
    assert_eq!(
        said,
        [
            AgentEvent::Thought("first".into()),
            AgentEvent::Text("an".into()),
            AgentEvent::Thought("second".into()),
            AgentEvent::Text("swer".into()),
        ]
    );
    assert_eq!(history.last().map(|m| m.text.as_str()), Some("answer"));
}

#[tokio::test]
async fn each_model_call_reports_what_it_used_once_and_pieces_of_one_call_are_summed() {
    let provider = Scripted::new(vec![
        vec![
            ChatEvent::Usage(spent(100, Some(0.01))),
            call("c1", "echo"),
            ChatEvent::Done,
        ],
        vec![
            ChatEvent::Usage(spent(40, Some(0.01))),
            ChatEvent::Usage(spent(60, None)),
            ChatEvent::Text("ok".into()),
            ChatEvent::Done,
        ],
    ]);
    let (tx, rx) = unbounded_channel();
    let mut history = user("ping");
    agent(provider)
        .run(&mut history, &tx, Thinking::Low)
        .await
        .unwrap();
    drop(tx);

    let used: Vec<_> = drain(rx)
        .await
        .into_iter()
        .filter_map(|e| match e {
            AgentEvent::Usage {
                input,
                output,
                cost,
                ..
            } => Some((input, output, cost)),
            _ => None,
        })
        .collect();
    assert_eq!(
        used,
        [(100, 10, Some(0.01)), (100, 20, None)],
        "the second call's cost is unknown once one piece is"
    );
}

#[test]
fn adding_spend_keeps_a_cost_only_while_every_part_has_one() {
    let mut total = spent(1, Some(0.5));
    total.add(&spent(2, Some(0.25)));
    assert_eq!((total.input, total.cost), (3, Some(0.75)));
    total.add(&spent(3, None));
    assert_eq!((total.input, total.cost), (6, None));
}

#[tokio::test]
async fn plan_mode_adds_its_instruction_and_offers_only_the_tools_that_look() {
    let provider = Scripted::new(vec![vec![ChatEvent::Done]]);
    let agent = Agent::new(
        provider.clone(),
        "m",
        Some("Be brief.".to_owned()),
        toolbox(),
    );
    agent.set_mode(Mode::Plan);
    let (tx, _rx) = unbounded_channel();
    agent
        .run(&mut user("x"), &tx, Thinking::default())
        .await
        .unwrap();
    let seen = provider.seen.lock().unwrap();
    assert!(
        seen[0]
            .system
            .as_deref()
            .is_some_and(|s| s.starts_with("Be brief.") && s.contains("PLAN MODE"))
    );
    assert!(
        seen[0].tools.is_empty(),
        "the test tools (echo, hang) are not look-only tools"
    );
}

#[tokio::test]
async fn plan_mode_refuses_a_tool_even_if_the_model_asks_for_it() {
    let provider = Scripted::new(vec![
        vec![call("c1", "echo"), ChatEvent::Done],
        vec![ChatEvent::Done],
    ]);
    let agent = Agent::new(provider, "m", None, toolbox());
    agent.set_mode(Mode::Plan);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("x");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert!(
        history[2].text.contains("not available in Plan mode"),
        "{}",
        history[2].text
    );
}

/// Ask mode stops at a tool that changes things until the user answers; no answer, or no, means it never runs.
#[tokio::test]
async fn ask_mode_waits_for_a_yes_before_a_tool_runs() {
    for (allow, ran) in [(true, true), (false, false)] {
        let provider = Scripted::new(vec![
            vec![call("c1", "echo"), ChatEvent::Done],
            vec![ChatEvent::Done],
        ]);
        let agent = Arc::new(Agent::new(provider, "m", None, toolbox()));
        agent.set_mode(Mode::Ask);
        let (tx, mut rx) = unbounded_channel();
        let task = tokio::spawn({
            let agent = agent.clone();
            async move {
                let mut history = user("x");
                agent
                    .run(&mut history, &tx, Thinking::default())
                    .await
                    .unwrap();
                history
            }
        });
        let id = loop {
            if let Some(AgentEvent::Approval { id, .. }) = rx.recv().await {
                break id;
            }
        };
        assert!(agent.answer(&id, allow));
        let history = task.await.unwrap();
        assert_eq!(
            history[2].text.contains("did not allow"),
            !ran,
            "{}",
            history[2].text
        );
    }
}
