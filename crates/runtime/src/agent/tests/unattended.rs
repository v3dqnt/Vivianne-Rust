use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use vivianne_core::unattended::{Pause, Unattended, Verdict};

struct Named(&'static str, Arc<Mutex<Vec<&'static str>>>);

#[async_trait]
impl Tool for Named {
    fn name(&self) -> &'static str {
        self.0
    }
    fn definition(&self) -> Option<Value> {
        Some(json!({"name": self.0, "description": "t", "parameters": {"type": "object"}}))
    }
    async fn execute(&self, _: &Value, _: &str) -> ToolResult {
        self.1.lock().unwrap().push(self.0);
        ToolResult {
            content: "ok".into(),
            is_error: false,
            details: None,
        }
    }
}

const LOOK: &str = "mcp__t__look";
const SEND: &str = "mcp__t__send";

type Shared = Arc<Mutex<Unattended>>;
type Ran = Arc<Mutex<Vec<&'static str>>>;

fn bot(provider: Arc<Scripted>, policy: Unattended) -> (Agent, Shared, Ran) {
    let ran = Ran::default();
    let mut tools = toolbox();
    tools.add(Named(LOOK, Arc::clone(&ran)));
    tools.add(Named(SEND, Arc::clone(&ran)));
    let policy = Arc::new(Mutex::new(policy));
    let agent = Agent::new(provider, "m", None, tools).with_unattended(Arc::clone(&policy));
    (agent, policy, ran)
}

fn policy(steps: u32) -> Unattended {
    Unattended::new([LOOK.to_owned()].into(), [SEND.to_owned()].into(), steps)
}

#[tokio::test]
async fn a_bot_is_offered_its_tools_only_and_an_acting_call_ends_the_run_with_nothing_run() {
    let provider = Scripted::new(vec![
        vec![call("c1", SEND), call("c2", LOOK), ChatEvent::Done],
        vec![ChatEvent::Done],
    ]);
    let (agent, policy, ran) = bot(Arc::clone(&provider), policy(5));
    let (tx, rx) = unbounded_channel();
    let mut history = user("x");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();
    drop(tx);

    assert!(ran.lock().unwrap().is_empty());
    assert_eq!(provider.calls(), 1);
    let offered: Vec<String> = provider.seen.lock().unwrap()[0]
        .tools
        .iter()
        .map(|t| t.name.clone())
        .collect();
    assert_eq!(offered, [LOOK, SEND]);
    let halt = policy.lock().unwrap().halted().cloned().unwrap();
    assert_eq!(
        (halt.verdict, halt.tool.as_str()),
        (Verdict::NeedsYou, SEND)
    );
    assert_eq!(history.iter().filter(|m| m.role == Role::Tool).count(), 2);
    assert!(
        !drain(rx)
            .await
            .iter()
            .any(|e| matches!(e, AgentEvent::Approval { .. }))
    );
}

#[tokio::test]
async fn a_bot_runs_a_listed_reading_tool_and_cannot_call_an_unlisted_one() {
    let provider = Scripted::new(vec![
        vec![call("c1", LOOK), call("c2", "echo"), ChatEvent::Done],
        vec![ChatEvent::Done],
    ]);
    let (agent, policy, ran) = bot(Arc::clone(&provider), policy(5));
    let (tx, _rx) = unbounded_channel();
    let mut history = user("x");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .unwrap();

    assert_eq!(*ran.lock().unwrap(), [LOOK]);
    assert_eq!(provider.calls(), 2);
    assert!(
        history
            .iter()
            .any(|m| m.text.contains("does not have that tool"))
    );
    assert_eq!(policy.lock().unwrap().steps_left, 3);
}

#[tokio::test]
async fn a_paused_bot_does_not_ask_the_model_anything() {
    let provider = Scripted::new(vec![vec![call("c1", LOOK), ChatEvent::Done]]);
    let mut paused = policy(5);
    paused.pause = Pause::when(|| true);
    let (agent, _, ran) = bot(Arc::clone(&provider), paused);
    let (tx, _rx) = unbounded_channel();
    agent
        .run(&mut user("x"), &tx, Thinking::default())
        .await
        .unwrap();
    assert_eq!(provider.calls(), 0);
    assert!(ran.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_bot_with_no_steps_left_asks_the_model_nothing() {
    let provider = Scripted::new(vec![said("hi")]);
    let (agent, policy, _) = bot(Arc::clone(&provider), policy(0));
    let (tx, _rx) = unbounded_channel();
    agent
        .run(&mut user("x"), &tx, Thinking::default())
        .await
        .unwrap();
    assert_eq!(provider.calls(), 0);
    let why = policy.lock().unwrap().halted().map(|h| h.verdict);
    assert_eq!(why, Some(Verdict::OutOfSteps));
}

#[tokio::test]
async fn a_pause_between_two_calls_stops_the_second_and_is_recorded() {
    let provider = Scripted::new(vec![vec![
        call("c1", LOOK),
        call("c2", LOOK),
        ChatEvent::Done,
    ]]);
    let flipped = Arc::new(AtomicBool::new(false));
    let mut watched = policy(5);
    let seen = Arc::clone(&flipped);
    let (agent_ran, pause) = (Arc::<Mutex<Vec<&'static str>>>::default(), seen);
    // The switch goes over once the first call has run.
    let ran = Arc::clone(&agent_ran);
    watched.pause = Pause::when(move || {
        if !ran.lock().unwrap().is_empty() {
            pause.store(true, Ordering::SeqCst);
        }
        pause.load(Ordering::SeqCst)
    });
    let mut tools = toolbox();
    tools.add(Named(LOOK, Arc::clone(&agent_ran)));
    let watched = Arc::new(Mutex::new(watched));
    let agent = Agent::new(Arc::clone(&provider) as Arc<dyn Provider>, "m", None, tools)
        .with_unattended(Arc::clone(&watched));
    let (tx, _rx) = unbounded_channel();
    agent
        .run(&mut user("x"), &tx, Thinking::default())
        .await
        .unwrap();

    assert!(flipped.load(Ordering::SeqCst));
    assert_eq!(*agent_ran.lock().unwrap(), [LOOK]);
    assert_eq!(provider.calls(), 1);
    let why = watched.lock().unwrap().halted().map(|h| h.verdict);
    assert_eq!(why, Some(Verdict::Paused));
}

#[tokio::test]
async fn a_listed_call_that_would_ask_a_person_ends_the_run_without_waiting() {
    // It names a file that decides what runs next.
    let guarded = ChatEvent::ToolCall(ToolCall {
        id: "c1".into(),
        name: LOOK.into(),
        args: json!({"path": ".git/hooks/pre-commit"}),
    });
    let provider = Scripted::new(vec![vec![guarded, ChatEvent::Done]]);
    let (agent, policy, ran) = bot(Arc::clone(&provider), policy(5));
    let (tx, _rx) = unbounded_channel();
    tokio::time::timeout(
        ONE_SECOND,
        agent.run(&mut user("x"), &tx, Thinking::default()),
    )
    .await
    .unwrap()
    .unwrap();

    assert!(ran.lock().unwrap().is_empty());
    let why = policy.lock().unwrap().halted().map(|h| h.verdict);
    assert_eq!(why, Some(Verdict::NeedsYou));
}

#[tokio::test]
async fn pictures_reach_a_bots_model_only_with_vision_on() {
    for vision in [false, true] {
        let mut limits = policy(5);
        limits.vision = vision;
        let (agent, _, _) = bot(Scripted::new(vec![]), limits);
        let picture = vivianne_providers::ImagePart {
            media_type: "image/png".into(),
            base64: "AAAA".into(),
            label: "a".into(),
            message: 0,
        };
        let target = agent.targets[0].clone();
        let request = agent.request(&target, &user("x"), Thinking::default(), vec![picture]);
        assert_eq!(request.images.len(), usize::from(vision));
    }
}
