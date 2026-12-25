use super::*;

#[tokio::test]
async fn stopping_mid_tool_still_answers_every_tool_call() {
    let provider = Scripted::new(vec![vec![
        call("c1", "hang"),
        call("c2", "echo"),
        ChatEvent::Done,
    ]]);
    let (tx, rx) = unbounded_channel();
    let mut history = user("x");
    let cancel = CancellationToken::new();
    let stopper = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(50)).await;
        stopper.cancel();
    });
    agent(provider)
        .run_until(&mut history, &tx, Thinking::default(), &cancel)
        .await
        .unwrap();
    drop(tx);

    let answered: Vec<_> = history
        .iter()
        .filter(|m| m.role == Role::Tool)
        .map(|m| m.tool_call_id.clone().unwrap_or_default())
        .collect();
    assert_eq!(answered, ["c1", "c2"]);
    assert!(history[2].text.contains("cancelled"));
    assert_eq!(drain(rx).await.last(), Some(&AgentEvent::Stopped));
}

#[tokio::test]
async fn a_question_to_the_person_waits_for_the_answer_and_gives_it_to_the_model() {
    use vivianne_interaction::{Answer, AnswerItem};
    let ask = ChatEvent::ToolCall(ToolCall {
        id: "q1".into(),
        name: "ask".into(),
        args: json!({ "questions": [{
            "id": "db",
            "question": "Which database?",
            "options": [{ "label": "Postgres" }, { "label": "SQLite" }]
        }]}),
    });
    let provider = Scripted::new(vec![vec![ask, ChatEvent::Done], vec![ChatEvent::Done]]);
    // Plan mode, which refuses everything that is not look-only: asking is one of those.
    let agent = Arc::new(Agent::new(provider, "m", None, toolbox()).with_questions());
    agent.set_mode(Mode::Plan);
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
        if let Some(AgentEvent::Question { id, .. }) = rx.recv().await {
            break id;
        }
    };
    // An answer that does not fit is refused and the question stays open.
    let wrong = Answer {
        answers: vec![AnswerItem {
            id: "db".into(),
            selected: vec!["Mongo".into()],
            custom: None,
        }],
    };
    assert!(agent.answer_questions(&id, wrong).is_err());
    let right = Answer {
        answers: vec![AnswerItem {
            id: "db".into(),
            selected: vec!["SQLite".into()],
            custom: None,
        }],
    };
    assert_eq!(agent.answer_questions(&id, right), Ok(()));
    let history = task.await.unwrap();
    assert_eq!(history[2].text, "Which database? (db): SQLite");
}

#[tokio::test]
async fn the_advisor_sees_what_the_agent_sent_and_its_verdict_reaches_the_model_in_plan_mode() {
    let consult = ChatEvent::ToolCall(ToolCall {
        id: "a1".into(),
        name: "consult_advisor".into(),
        args: json!({ "question": "sqlite or postgres?", "facts": ["one user (README)"] }),
    });
    let main = Scripted::new(vec![vec![consult, ChatEvent::Done], said("ok"), said("ok")]);
    let advisor = Scripted::new(vec![said(
        r#"{"verdict":"revise","points":["start with sqlite"]}"#,
    )]);
    let agent = Agent::new(main.clone(), "m", Some("SYS".into()), toolbox())
        .with_advisor(Target::new(advisor.clone(), "adv"));
    agent.set_mode(Mode::Plan);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("pick a database");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    // The model got the verdict back as the tool's result.
    assert!(history.iter().any(|m| m.text.contains("start with sqlite")));
    // The advisor was sent the same system text and first message, no tools, and its own turn last.
    let seen = advisor.seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert!(seen[0].tools.is_empty() && seen[0].model == "adv");
    assert_eq!(seen[0].messages[0].text, "pick a database");
    assert!(
        seen[0]
            .messages
            .last()
            .unwrap()
            .text
            .contains("sqlite or postgres?")
    );
    assert_eq!(seen[0].system, main.seen.lock().unwrap()[0].system);
}

#[tokio::test]
async fn a_plan_written_as_a_reply_is_sent_back_once_to_go_through_present_plan() {
    let main = Scripted::new(vec![said("1. do it"), said("1. do it")]);
    let advisor = Scripted::new(Vec::new());
    let agent =
        Agent::new(main.clone(), "m", None, toolbox()).with_advisor(Target::new(advisor, "adv"));
    agent.set_mode(Mode::Plan);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("plan it");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    // Told once, then let through: the advisor never blocks.
    assert_eq!(main.seen.lock().unwrap().len(), 2);
    assert!(
        history
            .iter()
            .any(|m| m.text.contains("calling present_plan"))
    );
}

#[tokio::test]
async fn without_an_advisor_a_plan_reply_ends_the_run() {
    let main = Scripted::new(vec![said("1. do it")]);
    let agent = Agent::new(main.clone(), "m", None, toolbox());
    agent.set_mode(Mode::Plan);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("plan it");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert_eq!(main.seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn an_agent_with_no_advisor_is_not_offered_its_tools() {
    let agent = Agent::new(Scripted::new(Vec::new()), "m", None, toolbox());
    let names: Vec<String> = agent
        .tools
        .definitions()
        .into_iter()
        .map(|d| d.name)
        .collect();
    assert!(
        !names
            .iter()
            .any(|n| n == "consult_advisor" || n == "present_plan")
    );
}

#[tokio::test]
async fn an_agent_that_cannot_ask_is_not_offered_the_tool() {
    let agent = Agent::new(Scripted::new(Vec::new()), "m", None, toolbox());
    assert!(agent.tools.definitions().iter().all(|d| d.name != "ask"));
    assert!(
        agent
            .answer_questions(
                "ask-1",
                vivianne_interaction::Answer {
                    answers: Vec::new()
                }
            )
            .is_err()
    );
}

#[tokio::test]
async fn a_run_of_an_agent_that_can_ask_still_closes_its_event_channel_when_it_ends() {
    let agent =
        Agent::new(Scripted::new(vec![said("done")]), "m", None, toolbox()).with_questions();
    let (tx, mut rx) = unbounded_channel();
    let mut history = user("x");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    drop(tx);
    // Whoever reads the events stops only when every sender is gone; the agent must not hold one.
    let closed = tokio::time::timeout(Duration::from_secs(5), async {
        while rx.recv().await.is_some() {}
    })
    .await;
    assert!(closed.is_ok());
}

#[tokio::test]
async fn a_turn_may_save_only_so_many_memories() {
    let mut tools = Toolbox::new(std::path::Path::new("."));
    tools.add(Remember);
    let mut reply: Vec<ChatEvent> = (0..7).map(|n| call(&format!("m{n}"), "remember")).collect();
    reply.push(ChatEvent::Done);
    let agent = Agent::new(
        Scripted::new(vec![reply, vec![ChatEvent::Done]]),
        "m",
        None,
        tools,
    );
    let (tx, _rx) = unbounded_channel();
    let mut history = user("x");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    let answers: Vec<&str> = history
        .iter()
        .filter(|m| m.role == Role::Tool)
        .map(|m| m.text.as_str())
        .collect();
    assert_eq!(
        answers
            .iter()
            .filter(|a| a.starts_with("Remembered"))
            .count(),
        5
    );
    assert_eq!(answers.iter().filter(|a| a.contains("the most")).count(), 2);
}
