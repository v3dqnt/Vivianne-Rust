use super::*;

#[tokio::test]
async fn unknown_tool_is_reported_to_the_model_not_fatal() {
    let provider = Scripted::new(vec![vec![call("c1", "nope")], vec![ChatEvent::Done]]);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("x");
    agent(provider)
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert!(history[2].text.starts_with("error: unknown tool"));
}

#[test]
fn an_unknown_tool_names_the_ones_it_may_have_meant() {
    let names = ["read", "read_tool_result", "write"];
    assert!(unknown_tool("reed_file", names.into_iter()).contains("Use only the tools"));
    let said = unknown_tool("read_file", names.into_iter());
    assert!(
        said.starts_with("unknown tool `read_file`") && said.contains("read, read_tool_result"),
        "{said}"
    );
}

#[tokio::test]
async fn the_model_is_told_when_the_step_limit_is_close() {
    let looping = (0..20).map(|_| vec![call("c", "echo")]).collect();
    let (tx, _rx) = unbounded_channel();
    let mut history = user("x");
    agent(Scripted::new(looping))
        .with_max_steps(12)
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    let warnings = history
        .iter()
        .filter(|m| m.text.contains("steps remain in this run"))
        .count();
    assert_eq!(warnings, 1);
    let at = history
        .iter()
        .position(|m| m.text.contains("steps remain"))
        .unwrap();
    // Seven steps ran before it: each is an assistant message and a tool result, after the person's own.
    assert_eq!(at, 1 + 2 * 6);
}

#[tokio::test]
async fn a_short_run_is_not_warned() {
    let looping = (0..5).map(|_| vec![call("c", "echo")]).collect();
    let (tx, _rx) = unbounded_channel();
    let mut history = user("x");
    agent(Scripted::new(looping))
        .with_max_steps(8)
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert!(!history.iter().any(|m| m.text.contains("steps remain")));
}

#[tokio::test]
async fn step_ceiling_stops_a_model_that_never_finishes() {
    let looping = (0..5).map(|_| vec![call("c", "echo")]).collect();
    let (tx, rx) = unbounded_channel();
    let mut history = user("x");
    agent(Scripted::new(looping))
        .with_max_steps(3)
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    drop(tx);
    assert_eq!(drain(rx).await.last(), Some(&AgentEvent::StepLimit));
}

#[tokio::test]
async fn reads_overlap_a_change_waits_for_them_and_answers_stay_in_the_models_order() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let (active, most) = (
        Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        Arc::new(std::sync::atomic::AtomicUsize::new(0)),
    );
    let mut tools = Toolbox::new(std::path::Path::new("."));
    for name in ["read", "write"] {
        tools.add(Probe {
            name,
            log: log.clone(),
            active: active.clone(),
            most: most.clone(),
        });
    }
    let provider = Scripted::new(vec![
        vec![
            probe_call("a", "read"),
            probe_call("b", "read"),
            probe_call("c", "read"),
            probe_call("w", "write"),
            probe_call("d", "read"),
            ChatEvent::Done,
        ],
        vec![ChatEvent::Text("ok".into()), ChatEvent::Done],
    ]);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("go");
    Agent::new(provider, "m", None, tools)
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    assert!(
        most.load(std::sync::atomic::Ordering::SeqCst) >= 3,
        "the three reads ran together"
    );
    let log = log.lock().unwrap().clone();
    let at = |entry: &str| {
        log.iter()
            .position(|l| l == entry)
            .unwrap_or_else(|| panic!("{entry} in {log:?}"))
    };
    assert!(
        at("start:w") > at("end:a") && at("start:w") > at("end:b") && at("start:w") > at("end:c"),
        "{log:?}"
    );
    assert!(
        at("start:d") > at("end:w"),
        "the read after the change waits for it: {log:?}"
    );
    let answers: Vec<&str> = history
        .iter()
        .filter(|m| m.role == Role::Tool)
        .map(|m| m.text.as_str())
        .collect();
    assert_eq!(answers, ["done a", "done b", "done c", "done w", "done d"]);
}

#[tokio::test]
async fn arguments_that_do_not_fit_the_schema_come_back_as_an_error_and_the_tool_never_runs() {
    let ran = Arc::new(Mutex::new(0));
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Strict(ran.clone()));
    let bad = ChatEvent::ToolCall(ToolCall {
        id: "x".into(),
        name: "strict".into(),
        args: json!({ "count": "three" }),
    });
    let missing = ChatEvent::ToolCall(ToolCall {
        id: "y".into(),
        name: "strict".into(),
        args: json!({}),
    });
    let good = ChatEvent::ToolCall(ToolCall {
        id: "z".into(),
        name: "strict".into(),
        args: json!({ "count": 3 }),
    });
    let provider = Scripted::new(vec![
        vec![bad, missing, good, ChatEvent::Done],
        vec![ChatEvent::Text("ok".into()), ChatEvent::Done],
    ]);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("go");
    Agent::new(provider, "m", None, tools)
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    let answers: Vec<&str> = history
        .iter()
        .filter(|m| m.role == Role::Tool)
        .map(|m| m.text.as_str())
        .collect();
    assert!(
        answers[0].starts_with("error: invalid arguments:")
            && answers[0].contains("\"count\" must be an integer"),
        "{answers:?}"
    );
    assert!(
        answers[1].contains("missing required property \"count\""),
        "{answers:?}"
    );
    assert_eq!(answers[2], "ran");
    assert_eq!(*ran.lock().unwrap(), 1, "only the call that fit ran");
}

#[tokio::test(start_paused = true)]
#[allow(clippy::duration_suboptimal_units)]
async fn a_call_that_outlasts_its_tools_own_limit_or_the_agents_is_stopped_with_an_error() {
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Sleepy(
        "own",
        Some(Duration::from_secs(2)),
        Duration::from_secs(60),
    ));
    tools.add(Sleepy("default", None, Duration::from_secs(60)));
    tools.add(Sleepy(
        "quick",
        Some(Duration::from_secs(2)),
        Duration::from_secs(1),
    ));
    let provider = Scripted::new(vec![
        vec![
            bare_call("a", "own"),
            bare_call("b", "default"),
            bare_call("c", "quick"),
            ChatEvent::Done,
        ],
        vec![ChatEvent::Text("ok".into()), ChatEvent::Done],
    ]);
    let mut history = user("go");
    run_with(
        Agent::new(provider, "m", None, tools).with_tool_timeout(Duration::from_secs(10)),
        &mut history,
    )
    .await;
    let answers = tool_answers(&history);
    assert!(
        answers[0].starts_with("error:") && answers[0].contains("did not finish within 2 seconds"),
        "{answers:?}"
    );
    assert!(
        answers[1].contains("did not finish within 10 seconds"),
        "{answers:?}"
    );
    assert_eq!(answers[2], "finished");
}

#[tokio::test]
async fn a_result_filter_changes_what_the_model_sees_and_leaves_failures_to_the_filter() {
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Echo);
    let provider = Scripted::new(vec![
        vec![call("c1", "echo"), ChatEvent::Done],
        vec![ChatEvent::Text("ok".into()), ChatEvent::Done],
    ]);
    let filter = ResultFilter::new(|call, mut result| {
        result.content = format!("[{}] {}", call.name, result.content.replace("pong", "***"));
        result
    });
    let mut history = user("go");
    run_with(
        Agent::new(provider, "m", None, tools).with_result_filter(filter),
        &mut history,
    )
    .await;
    assert_eq!(tool_answers(&history), ["[echo] ***"]);
}

#[tokio::test]
async fn a_tool_with_a_condition_is_offered_and_callable_only_while_it_holds() {
    let build = |model: &str| {
        let mut tools = Toolbox::new(std::path::Path::new("."));
        tools.add(Echo);
        tools.add_when(
            Sleepy("big_only", None, Duration::from_millis(1)),
            Arc::new(|step: &vivianne_tools::StepInfo| step.model == "big"),
        );
        let provider = Scripted::new(vec![
            vec![bare_call("a", "big_only"), ChatEvent::Done],
            vec![ChatEvent::Text("ok".into()), ChatEvent::Done],
        ]);
        (Agent::new(provider.clone(), model, None, tools), provider)
    };
    let (agent, provider) = build("big");
    let mut history = user("go");
    run_with(agent, &mut history).await;
    assert_eq!(tool_answers(&history), ["finished"]);
    assert!(
        provider.seen.lock().unwrap()[0]
            .tools
            .iter()
            .any(|t| t.name == "big_only")
    );

    let (agent, provider) = build("small");
    let mut history = user("go");
    run_with(agent, &mut history).await;
    assert!(
        !provider.seen.lock().unwrap()[0]
            .tools
            .iter()
            .any(|t| t.name == "big_only"),
        "not offered"
    );
    assert!(
        tool_answers(&history)[0].starts_with("error: unknown tool `big_only`"),
        "and not callable either"
    );
}

/// A group's tool is left out of the request, runs all the same when it is called by name, and is sent from then on;
/// Plan mode refuses it whether its group is open or not.
#[tokio::test]
async fn a_tool_on_demand_is_sent_once_it_is_wanted_and_never_slips_past_the_mode() {
    let build = |mode: Mode| {
        let mut tools = Toolbox::new(std::path::Path::new("."));
        tools.add(Echo);
        tools.add(Sleepy("repo_clone", None, Duration::from_millis(1)));
        let groups = tools.on_demand().clone();
        tools.add(vivianne_tools::on_demand::MoreTools(groups));
        let provider = Scripted::new(vec![
            vec![bare_call("a", "repo_clone"), ChatEvent::Done],
            vec![ChatEvent::Text("ok".into()), ChatEvent::Done],
        ]);
        let agent = Agent::new(provider.clone(), "m", None, tools);
        agent.set_mode(mode);
        (agent, provider)
    };
    let sent = |provider: &Scripted, step: usize| {
        provider.seen.lock().unwrap()[step]
            .tools
            .iter()
            .any(|t| t.name == "repo_clone")
    };
    let (agent, provider) = build(Mode::Auto);
    let mut history = user("go");
    run_with(agent, &mut history).await;
    assert_eq!(tool_answers(&history), ["finished"]);
    assert!(!sent(&provider, 0) && sent(&provider, 1));

    let (agent, provider) = build(Mode::Plan);
    let mut history = user("go");
    run_with(agent, &mut history).await;
    assert_ne!(tool_answers(&history), ["finished"]);
    assert!(!sent(&provider, 0) && !sent(&provider, 1));
}
