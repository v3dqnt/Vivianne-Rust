use super::*;

#[tokio::test(start_paused = true)]
async fn a_rate_limit_is_waited_out_and_leaves_no_trace_in_the_conversation() {
    let provider = Scripted::named(
        "p",
        vec![
            Reply::Refuse(RATE_LIMIT),
            Reply::FailFirst(RATE_LIMIT),
            Reply::Events(vec![ChatEvent::Text("hi".into()), ChatEvent::Done]),
        ],
    );
    let (tx, rx) = unbounded_channel();
    let mut history = user("x");
    let retry = RetryPolicy {
        backoff: crate::resilience::Backoff {
            jitter: 0.0,
            ..Default::default()
        },
        ..Default::default()
    };
    agent(provider.clone())
        .with_retry(retry)
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    drop(tx);

    assert_eq!(provider.calls(), 3);
    assert_eq!(history.len(), 2);
    assert_eq!(history[1].text, "hi");
    let seen = drain(rx).await;
    let retries: Vec<_> = seen
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Retrying { attempt, delay, .. } => Some((*attempt, *delay)),
            _ => None,
        })
        .collect();
    assert_eq!(retries, [(1, ONE_SECOND), (2, 2 * ONE_SECOND)]);
    let texts = seen
        .iter()
        .filter(|e| matches!(e, AgentEvent::Text(_)))
        .count();
    assert_eq!(texts, 1, "the retried calls showed the user nothing");
}

#[tokio::test(start_paused = true)]
async fn when_one_model_keeps_failing_the_next_is_used_and_the_switch_is_announced() {
    let broken = Scripted::named("a", (0..4).map(|_| Reply::Refuse(RATE_LIMIT)).collect());
    let working = Scripted::named(
        "b",
        vec![Reply::Events(vec![
            ChatEvent::Text("from b".into()),
            ChatEvent::Done,
        ])],
    );
    let agent = Agent::new(broken.clone(), "m1", None, toolbox())
        .with_fallbacks(vec![Target::new(working.clone(), "m2")]);
    let (tx, rx) = unbounded_channel();
    let mut history = user("x");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    drop(tx);

    assert_eq!(history[1].text, "from b");
    let switch = drain(rx).await.into_iter().find_map(|e| match e {
        AgentEvent::Fallback { from, to, .. } => Some((from, to)),
        _ => None,
    });
    assert_eq!(switch, Some(("a/m1".to_owned(), "b/m2".to_owned())));

    // The rescuer is tried first next time, so the limited model is not asked again.
    let before = broken.calls();
    let (tx, _rx) = unbounded_channel();
    let mut history = user("again");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert_eq!(broken.calls(), before);
}

#[tokio::test(start_paused = true)]
async fn a_bad_request_does_not_go_round_every_model() {
    let first = Scripted::named("a", vec![Reply::Refuse("400 invalid request: bad schema")]);
    let second = Scripted::named("b", vec![]);
    let agent = Agent::new(first, "m1", None, toolbox())
        .with_fallbacks(vec![Target::new(second.clone(), "m2")]);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("x");
    let error = agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("bad schema"));
    assert_eq!(second.calls(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_timeout_goes_to_the_model_its_rule_names_not_to_the_fallbacks() {
    let broken = Scripted::named("a", vec![Reply::Refuse("request timed out")]);
    let fallback = Scripted::named("b", vec![]);
    let chosen = Scripted::named(
        "c",
        vec![Reply::Events(vec![
            ChatEvent::Text("from c".into()),
            ChatEvent::Done,
        ])],
    );
    let rules = rules_for(
        Rule {
            retries: 0,
            wait: Duration::from_secs(1),
            then: Then::Fallbacks,
        },
        Rule {
            retries: 0,
            wait: Duration::from_secs(1),
            then: Then::Models(vec![Target::new(chosen.clone(), "m3")]),
        },
    );
    let agent = Agent::new(broken.clone(), "m1", None, toolbox())
        .with_fallbacks(vec![Target::new(fallback.clone(), "m2")])
        .with_rules(rules);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("x");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    assert_eq!(history[1].text, "from c");
    assert_eq!(broken.calls(), 1, "its rule asks for no retry");
    assert_eq!(fallback.calls(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_rule_that_says_stop_ends_the_run_and_its_retries_are_the_number_asked_for() {
    let broken = Scripted::named("a", (0..8).map(|_| Reply::Refuse(RATE_LIMIT)).collect());
    let fallback = Scripted::named("b", vec![]);
    let rules = rules_for(
        Rule {
            retries: 2,
            wait: Duration::from_secs(1),
            then: Then::Stop,
        },
        Rule {
            retries: 0,
            wait: Duration::from_secs(1),
            then: Then::Stop,
        },
    );
    let agent = Agent::new(broken.clone(), "m1", None, toolbox())
        .with_fallbacks(vec![Target::new(fallback.clone(), "m2")])
        .with_rules(rules);
    let (tx, _rx) = unbounded_channel();
    let mut history = user("x");
    let error = agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("rate limit"));
    assert_eq!(broken.calls(), 3, "the call and two retries");
    assert_eq!(fallback.calls(), 0);
}
