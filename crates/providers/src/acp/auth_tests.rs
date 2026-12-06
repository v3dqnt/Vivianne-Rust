use serde_json::json;

use super::super::conn::testing::harness;
use super::*;

#[test]
fn methods_are_read_in_each_versions_shape_with_terminal_ones_given_a_command() {
    let mut claude = harness("claude-acp");
    claude.name = "Claude Code".into();
    let v2 = json!({"authMethods": [
        {"methodId": "browser", "name": "Sign in with your browser", "type": "agent"},
        {"methodId": "term", "name": "Terminal", "type": "terminal"}
    ]});
    let methods = methods_in(&v2, true, &claude);
    assert_eq!(
        (
            methods[0].id.as_str(),
            &methods[0].kind,
            methods[0].command.as_deref()
        ),
        ("browser", &AuthKind::Agent, None)
    );
    assert_eq!(
        (&methods[1].kind, methods[1].command.as_deref()),
        (&AuthKind::Terminal, Some("claude"))
    );
    let v1 = json!({"authMethods": [{"id": "oauth", "name": "OAuth"}]});
    let methods = methods_in(&v1, false, &claude);
    assert_eq!(
        (methods[0].id.as_str(), &methods[0].kind),
        ("oauth", &AuthKind::Agent)
    );
}

#[test]
fn an_agent_that_names_no_way_gets_the_one_it_is_known_to_take() {
    let methods = methods_in(&json!({}), true, &harness("codex-acp"));
    assert_eq!(methods.len(), 1);
    assert_eq!(methods[0].command.as_deref(), Some("codex login"));
    assert!(methods_in(&json!({}), true, &harness("unknown-agent")).is_empty());
}

/// An agent that has finished `initialize` as a v2 agent offering one browser sign-in.
async fn ready_agent() -> (std::sync::Arc<Conn>, super::super::conn::testing::Peer) {
    use super::super::conn::testing::peer;
    let (conn, mut agent) = peer("mock");
    let ready = tokio::spawn({
        let conn = conn.clone();
        async move { super::super::conn::handshake(&conn, &harness("claude-acp")).await }
    });
    agent
        .hello_version(
            2,
            json!({}),
            json!([{"methodId": "browser", "name": "Browser", "type": "agent"}]),
        )
        .await;
    assert!(ready.await.is_ok_and(|r| r.is_ok()));
    (conn, agent)
}

#[tokio::test]
async fn an_agent_that_refuses_a_session_is_not_signed_in_and_lists_the_ways() {
    let (conn, mut agent) = ready_agent().await;
    let asked = tokio::spawn({
        let conn = conn.clone();
        async move { verify(&conn, &harness("claude-acp"), "/p", Depth::Thorough, false).await }
    });
    let request = agent.recv().await;
    assert_eq!(request["method"], "session/new");
    agent
        .refuse(
            &request["id"],
            -32000,
            "authentication required",
            Value::Null,
        )
        .await;
    let state = asked.await.unwrap_or(AuthState::Failed(String::new()));
    assert!(
        matches!(&state, AuthState::NeedsSignIn(m) if m.len() == 1 && m[0].id == "browser"),
        "{state:?}"
    );
}

#[tokio::test]
async fn an_agent_that_opens_a_session_but_fails_the_question_is_not_signed_in() {
    // The Claude adapter checks its credentials only when it is asked something.
    let (conn, mut agent) = ready_agent().await;
    let asked = tokio::spawn({
        let conn = conn.clone();
        async move { verify(&conn, &harness("claude-acp"), "/p", Depth::Thorough, false).await }
    });
    let open = agent.open_planning("probe").await;
    assert_eq!(open["method"], "session/new");
    let prompt = agent.prompt().await;
    agent
        .refuse(
            &prompt["id"],
            -32000,
            "Authentication required: OAuth session expired",
            Value::Null,
        )
        .await;
    let state = asked.await.unwrap_or(AuthState::Failed(String::new()));
    assert!(matches!(&state, AuthState::NeedsSignIn(_)), "{state:?}");
}

#[tokio::test]
async fn an_agent_that_answers_the_question_is_signed_in() {
    let (conn, mut agent) = ready_agent().await;
    let asked = tokio::spawn({
        let conn = conn.clone();
        async move { verify(&conn, &harness("claude-acp"), "/p", Depth::Thorough, false).await }
    });
    agent.open_planning("probe").await;
    let prompt = agent.prompt().await;
    assert_eq!(
        prompt["params"]["prompt"][0]["text"],
        "Reply with the single word: ok"
    );
    agent
        .update(
            "probe",
            json!({"sessionUpdate": "agent_message_chunk", "content": {"text": "ok"}}),
        )
        .await;
    agent
        .update(
            "probe",
            json!({"sessionUpdate": "state_update", "state": "idle"}),
        )
        .await;
    agent.answer(&prompt["id"], json!({})).await;
    assert_eq!(
        asked.await.unwrap_or(AuthState::Failed(String::new())),
        AuthState::SignedIn
    );
}

#[tokio::test]
async fn a_quick_check_of_an_agent_known_to_be_signed_in_does_not_even_start_it() {
    let mut gone = harness("claude-acp");
    gone.launcher = "viv-no-such-program".into();
    assert_eq!(
        ask(&gone, Depth::Quick, true, false).await,
        Ok(AuthState::SignedIn)
    );
    // Without that memory, or asked to be sure, it has to be started, which here it can't be.
    assert!(ask(&gone, Depth::Quick, false, false).await.is_err());
    assert!(ask(&gone, Depth::Thorough, true, false).await.is_err());
}

#[tokio::test]
async fn an_agent_that_was_refused_is_asked_a_question_whatever_it_says_of_itself() {
    let (conn, mut agent) = ready_agent().await;
    let asked = tokio::spawn({
        let conn = conn.clone();
        async move { verify(&conn, &harness("claude-acp"), "/p", Depth::Quick, true).await }
    });
    agent.send(json!({"jsonrpc": "2.0", "method": "auth/status_update", "params": {"state": "authenticated"}})).await;
    agent.open_planning("probe").await;
    let prompt = agent.prompt().await;
    agent
        .refuse(
            &prompt["id"],
            -32000,
            "Authentication required: OAuth session expired",
            Value::Null,
        )
        .await;
    let state = asked.await.unwrap_or(AuthState::Failed(String::new()));
    assert!(matches!(&state, AuthState::NeedsSignIn(_)), "{state:?}");
}

#[test]
fn a_turn_that_answers_proves_the_sign_in_and_only_a_sign_in_failure_disproves_it() {
    let failed = |why: &str| Outcome::Failed(why.to_owned());
    assert_eq!(proves(&Outcome::Finished), Some(true));
    assert_eq!(
        proves(&failed("Claude Agent needs you to sign in.")),
        Some(false)
    );
    assert_eq!(proves(&failed("rate limit reached")), None);
    assert_eq!(proves(&Outcome::Stopped), None);
}

#[tokio::test]
async fn a_quick_check_believes_what_the_agent_says_without_asking_it_a_question() {
    for (state, signed_in) in [("authenticated", true), ("unauthenticated", false)] {
        let (conn, mut agent) = ready_agent().await;
        let asked = tokio::spawn({
            let conn = conn.clone();
            async move { verify(&conn, &harness("claude-acp"), "/p", Depth::Quick, false).await }
        });
        agent.send(json!({"jsonrpc": "2.0", "method": "auth/status_update", "params": {"state": state}})).await;
        agent.open_planning("probe").await;
        let result = asked.await.unwrap_or(AuthState::Failed(String::new()));
        if signed_in {
            assert_eq!(result, AuthState::SignedIn);
        } else {
            assert!(matches!(result, AuthState::NeedsSignIn(_)), "{result:?}");
        }
        assert!(
            agent
                .next_within(150)
                .await
                .is_none_or(|frame| frame["method"] != "session/prompt"),
            "no question was asked"
        );
    }
}

#[test]
fn the_agents_own_sign_in_words_are_recognised() {
    assert!(says_sign_in(
        "Claude Agent needs you to sign in. Run `claude` once"
    ));
    assert!(says_sign_in(
        "Authentication required: Failed to authenticate"
    ));
    assert!(!says_sign_in("rate limit reached"));
}
