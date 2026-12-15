use super::*;

#[test]
fn an_agent_that_can_read_is_told_what_an_at_path_means() {
    let tools = Toolbox::coding(std::path::Path::new("."));
    let agent = Agent::new(Scripted::new(Vec::new()), "m", None, tools);
    let sent = agent.system_prompt(Mode::Ask).unwrap_or_default();
    assert!(
        sent.contains(vivianne_context::file_ref::FILE_REFERENCE_PROMPT),
        "{sent}"
    );
}

#[tokio::test]
async fn a_prompt_section_can_be_added_in_order_replaced_by_name_and_taken_back_out() {
    let provider = Scripted::new(
        vec![vec![ChatEvent::Text("a".into()), ChatEvent::Done]; 3]
            .into_iter()
            .collect(),
    );
    let agent = Agent::new(
        provider.clone(),
        "m",
        Some("DIRECTIVE".to_owned()),
        toolbox(),
    );
    // The mode's own block is part of every prompt; what this test follows is everything else.
    let mode = agent
        .mode()
        .prompt_section()
        .expect("every mode has a block");
    let bare = |system: Option<String>| {
        system
            .unwrap_or_default()
            .replace(&format!("\n\n{mode}"), "")
            .replace(&format!("{mode}\n\n"), "")
    };
    agent.set_section("rules", crate::sections::order::DEFAULT, "RULES");
    agent.set_section("early", 50, "EARLY");
    agent.set_dynamic_section("clock", 700, || Some("NOW".to_owned()));
    let (tx, _rx) = unbounded_channel();
    agent
        .run(&mut user("go"), &tx, Thinking::default())
        .await
        .expect("runs");
    let sent = bare(provider.seen.lock().unwrap()[0].system.clone());
    assert_eq!(sent, "EARLY\n\nDIRECTIVE\n\nRULES\n\nNOW");

    agent.set_section("system", crate::sections::order::SYSTEM, "REPLACED");
    assert!(agent.remove_section("early") && agent.remove_section("clock"));
    agent
        .run(&mut user("again"), &tx, Thinking::default())
        .await
        .expect("runs");
    assert_eq!(
        bare(provider.seen.lock().unwrap()[1].system.clone()),
        "REPLACED\n\nRULES"
    );
    assert!(agent.remove_section("system"));
    agent
        .run(&mut user("third"), &tx, Thinking::default())
        .await
        .expect("runs");
    assert_eq!(
        bare(provider.seen.lock().unwrap()[2].system.clone()),
        "DIRECTIVE\n\nRULES",
        "the built-in comes back"
    );
}

#[tokio::test]
async fn a_message_sent_during_a_run_is_added_before_the_next_model_call() {
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Echo);
    let provider = Scripted::new(vec![
        vec![call("c1", "echo"), ChatEvent::Done],
        vec![ChatEvent::Text("done".into()), ChatEvent::Done],
    ]);
    let agent = Agent::new(provider.clone(), "m", None, tools);
    agent.steer("also mind the tests");
    assert!(agent.has_steering());
    let mut history = user("go");
    run_with(agent, &mut history).await;
    let typed: Vec<&str> = history
        .iter()
        .filter(|m| m.is_typed())
        .map(|m| m.text.as_str())
        .collect();
    assert_eq!(typed, ["go", "also mind the tests"]);
    assert!(
        history
            .iter()
            .filter(|m| m.is_typed())
            .all(|m| m.at.is_some() || m.text == "go")
    );
}

#[tokio::test]
async fn a_message_sent_while_a_tool_runs_is_in_front_of_the_models_next_call() {
    let cell: Arc<std::sync::OnceLock<Arc<Agent>>> = Arc::new(std::sync::OnceLock::new());
    #[allow(clippy::items_after_statements)]
    struct Steering(Arc<std::sync::OnceLock<Arc<Agent>>>);
    #[async_trait]
    #[allow(clippy::items_after_statements)]
    impl Tool for Steering {
        #[allow(clippy::unnecessary_literal_bound)]
        fn name(&self) -> &str {
            "late"
        }
        async fn execute(&self, _args: &Value, _cwd: &str) -> ToolResult {
            if let Some(agent) = self.0.get() {
                agent.steer("one more thing");
            }
            ToolResult {
                content: "ok".into(),
                is_error: false,
                details: None,
            }
        }
    }
    let provider = Scripted::new(vec![
        vec![bare_call("a", "late"), ChatEvent::Done],
        vec![ChatEvent::Text("done".into()), ChatEvent::Done],
    ]);
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Steering(cell.clone()));
    let agent = Arc::new(Agent::new(provider.clone(), "m", None, tools));
    let _ = cell.set(agent.clone());
    let (tx, _rx) = unbounded_channel();
    let mut history = user("go");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    assert_eq!(provider.calls(), 2);
    let seen = provider.seen.lock().unwrap();
    assert!(
        seen[1].messages.iter().any(|m| m.text == "one more thing"),
        "the second call already carried it"
    );
}

#[tokio::test]
async fn jobs_start_only_so_many_runs_in_a_row_until_the_person_speaks() {
    let replies = (0..=MAX_WAKES + 1)
        .map(|_| vec![ChatEvent::Text("ok".into()), ChatEvent::Done])
        .collect();
    let agent = Agent::new(Scripted::new(replies), "m", None, toolbox());
    let mut history = Vec::new();
    for round in 0..MAX_WAKES {
        agent.steer(format!("job {round} ended"));
        let said = agent.take_waiting().expect("under the cap");
        history.push(Message::new(Role::User, said));
        let (tx, _rx) = unbounded_channel();
        agent
            .run(&mut history, &tx, Thinking::default())
            .await
            .expect("runs");
    }
    agent.steer("one more ended");
    assert_eq!(agent.take_waiting(), None);
    assert!(agent.has_steering(), "it waits for the person");
    history.push(Message::new(Role::User, "go on"));
    let (tx, _rx) = unbounded_channel();
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    agent.steer("another ended");
    assert!(agent.take_waiting().is_some());
}

#[tokio::test]
async fn a_stopped_turn_stops_its_subagents_and_a_finished_one_leaves_them() {
    let agent = Agent::new(Scripted::new(Vec::new()), "m", None, toolbox());
    agent.set_thread("stop-subagents");
    let caller = agent.caller().expect("a caller");
    let job = crate::orchestration::CodingJob {
        agent: "claude-acp".to_owned(),
        folder: std::env::temp_dir(),
        prompt: "work".to_owned(),
        read_only: false,
    };
    let handle = crate::orchestration::start_coding(
        Arc::new(Waiting),
        &caller,
        "agent-1".into(),
        "works".into(),
        job,
    )
    .expect("started");
    let (tx, _rx) = unbounded_channel();
    let mut history = user("go");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    assert!(
        !handle.status().is_done(),
        "a turn that finished leaves it working"
    );
    let cancel = CancellationToken::new();
    cancel.cancel();
    history.push(Message::new(Role::User, "again"));
    agent
        .run_until(&mut history, &tx, Thinking::default(), &cancel)
        .await
        .expect("stops");
    assert!(
        matches!(handle.status(), crate::orchestration::Status::Cancelled(_)),
        "{:?}",
        handle.status()
    );
}

#[tokio::test]
async fn steering_that_arrives_as_the_model_finishes_gets_one_more_step() {
    let scripted = Scripted::new(vec![
        vec![ChatEvent::Text("first answer".into()), ChatEvent::Done],
        vec![
            ChatEvent::Text("answer to the extra".into()),
            ChatEvent::Done,
        ],
    ]);
    let cell: Arc<std::sync::OnceLock<Arc<Agent>>> = Arc::new(std::sync::OnceLock::new());
    let provider = Arc::new(Interrupting {
        agent: cell.clone(),
        inner: scripted.clone(),
    });
    let agent = Arc::new(Agent::new(provider, "m", None, toolbox()));
    let _ = cell.set(agent.clone());
    let (tx, _rx) = unbounded_channel();
    let mut history = user("go");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    assert_eq!(
        scripted.calls(),
        2,
        "a second call answered what was said during the first"
    );
    assert_eq!(
        history.last().map(|m| m.text.as_str()),
        Some("answer to the extra")
    );
    assert!(!agent.has_steering());
}

#[tokio::test]
async fn the_conversation_is_saved_before_each_model_request_and_before_the_tools_of_a_step_run() {
    let saved: Arc<Mutex<Vec<(usize, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let provider = Scripted::new(vec![
        vec![call("c1", "echo"), ChatEvent::Done],
        vec![ChatEvent::Text("done".into()), ChatEvent::Done],
    ]);
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Echo);
    let agent = Agent::new(provider, "m", None, tools);
    let log = saved.clone();
    agent.set_checkpoint(Some(Checkpoint::new(move |history: &[Message]| {
        log.lock().unwrap().push((
            history.len(),
            history
                .last()
                .map(|m| m.role)
                .map_or("none", |r| {
                    if r == Role::Tool {
                        "tool"
                    } else if r == Role::Assistant {
                        "assistant"
                    } else {
                        "user"
                    }
                })
                .to_owned(),
        ));
        Ok(())
    })));
    let (tx, _rx) = unbounded_channel();
    let mut history = user("go");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    let saved = saved.lock().unwrap().clone();
    // Before request 1 (the person's message); before the tool ran (the model's call is in); before request 2 (the result is in).
    assert_eq!(
        saved,
        [
            (1, "user".to_owned()),
            (2, "assistant".to_owned()),
            (3, "tool".to_owned())
        ]
    );
}

#[tokio::test]
async fn a_failed_save_stops_the_run_before_the_model_is_asked_or_a_tool_runs() {
    let provider = Scripted::new(vec![vec![call("c1", "echo"), ChatEvent::Done]]);
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Echo);
    let agent = Agent::new(provider.clone(), "m", None, tools);
    agent.set_checkpoint(Some(Checkpoint::new(|_: &[Message]| {
        Err("disk full".to_owned())
    })));
    let (tx, _rx) = unbounded_channel();
    let mut history = user("go");
    let error = agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap_err();
    assert!(
        matches!(&error, AgentError::Checkpoint(why) if why == "disk full"),
        "{error}"
    );
    assert_eq!(provider.calls(), 0, "the model was never asked");
    // A save that fails only after the model answered stops the tools from running.
    let provider = Scripted::new(vec![vec![call("c1", "echo"), ChatEvent::Done]]);
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Echo);
    let agent = Agent::new(provider.clone(), "m", None, tools);
    let saves = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = saves.clone();
    agent.set_checkpoint(Some(Checkpoint::new(move |_: &[Message]| {
        if counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Ok(())
        } else {
            Err("gone".to_owned())
        }
    })));
    let mut history = user("go");
    assert!(
        agent
            .run(&mut history, &tx, Thinking::default())
            .await
            .is_err()
    );
    assert_eq!(provider.calls(), 1);
    assert!(
        history.iter().all(|m| m.role != Role::Tool),
        "no tool ran, so there is no result: {history:?}"
    );
}

#[tokio::test]
async fn without_a_place_to_save_nothing_is_asked_of_anyone() {
    let provider = Scripted::new(vec![vec![ChatEvent::Text("hi".into()), ChatEvent::Done]]);
    let agent = Agent::new(provider, "m", None, toolbox());
    let (tx, _rx) = unbounded_channel();
    let mut history = user("go");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
}
