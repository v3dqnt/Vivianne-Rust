//! More tests for `tests.rs`.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn a_retained_function_uses_the_bindings_of_the_run_that_calls_it() {
    let rt = runtime(ExecutionMode::Persistent);
    let owner = rt.new_owner();
    let with = |program: &str, answer: &'static str| RunRequest {
        program: program.to_owned(),
        state_owner: Some(owner),
        bindings: vec![namespace(
            "host",
            vec![("name", function(move |_| async move { Ok(json!(answer)) }))],
            None,
        )],
        ..RunRequest::default()
    };
    go_with(
        &rt,
        with(
            "async function ask() { return await host.name(); } 0",
            "first",
        ),
    )
    .await;
    // A promise as the last value is waited for, and the retained function resolves through this run's bindings.
    let second = go_with(&rt, with("ask()", "second")).await;
    assert_eq!(second.value, Some(json!("second")), "{second:?}");
    rt.release(owner).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn calls_that_nothing_awaits_are_not_answered_after_the_program_has_ended() {
    let rt = runtime(ExecutionMode::Persistent);
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let host = namespace(
        "host",
        vec![(
            "hit",
            function(move |_| {
                let counted = counted.clone();
                async move {
                    counted.fetch_add(1, Ordering::SeqCst);
                    Ok(json!(true))
                }
            }),
        )],
        None,
    );
    let result = go_with(
        &rt,
        RunRequest {
            program: "host.hit(); ({ ok: 1 })".into(),
            bindings: vec![host.clone()],
            ..RunRequest::default()
        },
    )
    .await;
    assert_eq!(result.value, Some(json!({ "ok": 1 })), "{result:?}");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        0,
        "a program that ends without awaiting a call does not wait for it"
    );
    let awaited = go_with(
        &rt,
        RunRequest {
            program: "Promise.all([host.hit(), host.hit()]).then((all) => all.length)".into(),
            bindings: vec![host],
            ..RunRequest::default()
        },
    )
    .await;
    assert_eq!(
        (awaited.value, calls.load(Ordering::SeqCst)),
        (Some(json!(2)), 2)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn two_runs_of_one_owner_at_once_are_refused_as_misuse() {
    let rt = Arc::new(runtime(ExecutionMode::Persistent));
    let owner = rt.new_owner();
    let slow = RunRequest {
        program: "await_me = 1; while (true) {}".into(),
        state_owner: Some(owner),
        timeout: Timeout::Ms(600),
        ..RunRequest::default()
    };
    let spec = rt.resolve(slow).expect("resolves");
    let first = {
        let rt = rt.clone();
        tokio::spawn(async move { rt.run(spec).await })
    };
    tokio::time::sleep(Duration::from_millis(150)).await;
    let second = rt
        .resolve(RunRequest {
            program: "1".into(),
            state_owner: Some(owner),
            ..RunRequest::default()
        })
        .expect("resolves");
    assert!(
        rt.run(second)
            .await
            .unwrap_err()
            .contains("already running")
    );
    assert_eq!(
        error_of(&first.await.expect("joins").expect("runs")).kind,
        FailureKind::Timeout
    );
    rt.release(owner).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn resolving_fills_defaults_caps_deadlines_and_refuses_what_it_cannot_honour() {
    let rt = Runtime::new(Config {
        timeout_ms: 1000,
        max_timeout_ms: 5000,
        ..Config::default()
    })
    .expect("runtime");
    let spec = |timeout: Timeout| {
        rt.resolve(RunRequest {
            program: "1".into(),
            timeout,
            ..RunRequest::default()
        })
    };
    assert_eq!(spec(Timeout::Default).expect("ok").timeout_ms, Some(1000));
    assert_eq!(spec(Timeout::Ms(300)).expect("ok").timeout_ms, Some(300));
    assert_eq!(
        spec(Timeout::Ms(999_999)).expect("ok").timeout_ms,
        Some(5000),
        "capped"
    );
    assert_eq!(spec(Timeout::None).expect("ok").timeout_ms, None);
    assert!(spec(Timeout::Ms(0)).is_err());
    assert!(
        rt.resolve(RunRequest {
            program: "1".into(),
            cwd: Some("relative/dir".into()),
            ..RunRequest::default()
        })
        .is_err()
    );
    assert!(
        rt.resolve(RunRequest {
            program: "1".into(),
            bindings: vec![namespace("console", vec![], None)],
            ..RunRequest::default()
        })
        .is_err()
    );
    assert!(
        rt.resolve(RunRequest {
            program: "1".into(),
            bindings: vec![
                namespace("tools", vec![], None),
                namespace("tools", vec![], None)
            ],
            ..RunRequest::default()
        })
        .is_err()
    );
    assert_eq!(rt.timeout(), (1000, 5000));
}

#[test]
fn settings_must_be_positive_and_the_default_deadline_may_not_exceed_the_cap() {
    assert!(Config::default().validate().is_ok());
    assert!(
        Config {
            timeout_ms: 0,
            ..Config::default()
        }
        .validate()
        .is_err()
    );
    assert!(
        Config {
            timeout_ms: 10,
            max_timeout_ms: 5,
            ..Config::default()
        }
        .validate()
        .is_err()
    );
    assert!(
        Config {
            limits: Limits {
                max_pending_calls: 0,
                ..Config::default().limits
            },
            ..Config::default()
        }
        .validate()
        .is_err()
    );
    let rt = Runtime::new(Config::default()).expect("runtime");
    assert_eq!(
        (rt.language(), rt.isolation(), rt.program_format()),
        ("javascript", "thread", ProgramFormat::FunctionBody)
    );
    assert!(rt.execution_instructions().contains("async function"));
    let persistent = Runtime::new(Config {
        mode: ExecutionMode::Persistent,
        ..Config::default()
    })
    .expect("runtime");
    assert!(
        persistent.retains_state()
            && persistent
                .execution_instructions()
                .contains("stay for the next run")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn after_disposal_nothing_runs_and_every_environment_is_gone() {
    let rt = runtime(ExecutionMode::Persistent);
    let owner = rt.new_owner();
    go_with(
        &rt,
        RunRequest {
            program: "var x = 1;".into(),
            state_owner: Some(owner),
            ..RunRequest::default()
        },
    )
    .await;
    rt.dispose().await;
    assert!(
        rt.resolve(RunRequest {
            program: "1".into(),
            ..RunRequest::default()
        })
        .is_err()
    );
    let spec = RunSpec {
        program: "1".into(),
        state_owner: None,
        bindings: vec![],
        cwd: std::env::temp_dir(),
        timeout_ms: Some(1000),
        cancel: None,
    };
    assert!(rt.run(spec).await.is_err());
}
