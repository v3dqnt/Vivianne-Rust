use super::*;
use crate::agent::hazard::Judge;

async fn asked_in_auto(judged: bool, tool: &str) -> bool {
    let provider = Scripted::new(vec![vec![call("c1", tool), ChatEvent::Done]]);
    let mut agent = Agent::new(provider, "m", None, toolbox());
    agent.hazard = Judge(Arc::new(move |_| Box::pin(async move { judged })));
    agent.set_mode(Mode::Auto);
    let agent = Arc::new(agent);
    let (tx, mut rx) = unbounded_channel();
    let run = tokio::spawn({
        let agent = agent.clone();
        async move {
            agent
                .run(&mut user("x"), &tx, Thinking::default())
                .await
                .unwrap();
        }
    });
    let mut asked = false;
    while let Some(event) = rx.recv().await {
        if let AgentEvent::Approval { id, .. } = event {
            asked = true;
            assert!(agent.answer(&id, false));
        }
    }
    run.await.unwrap();
    asked
}

#[tokio::test]
async fn a_hazardous_call_asks_even_in_auto_and_only_far_reaching_tools_are_judged() {
    assert!(asked_in_auto(true, "shell").await);
    assert!(!asked_in_auto(false, "shell").await);
    assert!(!asked_in_auto(true, "echo").await);
}
