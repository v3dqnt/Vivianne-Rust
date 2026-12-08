use std::sync::Mutex;

use serde_json::json;
use vivianne_tools::Tool;

use super::*;

/// Answers from a script and keeps what it was asked.
struct Scripted {
    replies: Mutex<Vec<Result<String, String>>>,
    seen: Mutex<Vec<(Option<String>, Vec<Message>)>>,
}

impl Scripted {
    fn new(replies: &[Result<&str, &str>]) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(
                replies
                    .iter()
                    .rev()
                    .map(|r| r.map(str::to_owned).map_err(str::to_owned))
                    .collect(),
            ),
            seen: Mutex::new(Vec::new()),
        })
    }
}

#[async_trait]
impl Counsel for Scripted {
    async fn answer(
        &self,
        system: Option<String>,
        messages: Vec<Message>,
    ) -> Result<String, String> {
        self.seen.lock().unwrap().push((system, messages));
        self.replies
            .lock()
            .unwrap()
            .pop()
            .unwrap_or_else(|| Err("script ran out".into()))
    }
}

fn advisory(script: &Arc<Scripted>) -> Arc<Advisory> {
    let a = Advisory::new(script.clone());
    a.see(
        Some("SYSTEM".into()),
        &[Message::new(Role::User, "build it")],
    );
    a
}

const APPROVE: &str = r#"{"verdict":"approve"}"#;
const REVISE: &str = r#"{"verdict":"revise","points":["the schema has no index"]}"#;

#[tokio::test]
async fn the_advisor_gets_the_same_prefix_then_its_own_turn_and_no_tools() {
    let script = Scripted::new(&[Ok(APPROVE)]);
    let a = advisory(&script);
    let tool = ConsultAdvisor(a);
    let out = tool
        .execute(
            &json!({"question": "use sqlite?", "facts": ["repo has no db (Cargo.toml)"]}),
            ".",
        )
        .await;
    assert!(!out.is_error && out.content.contains("approve"));
    let seen = script.seen.lock().unwrap();
    let (system, messages) = &seen[0];
    assert_eq!(system.as_deref(), Some("SYSTEM"));
    assert_eq!(messages[0].text, "build it");
    let last = &messages.last().unwrap().text;
    assert!(last.contains("use sqlite?") && last.contains("repo has no db (Cargo.toml)"));
}

#[tokio::test]
async fn a_malformed_reply_is_retried_once_then_the_advisor_counts_as_down() {
    let script = Scripted::new(&[Ok("looks fine to me"), Ok(APPROVE)]);
    let out = ConsultAdvisor(advisory(&script))
        .execute(&json!({"question": "q", "facts": []}), ".")
        .await;
    assert!(!out.is_error, "{}", out.content);
    assert_eq!(script.seen.lock().unwrap().len(), 2);

    let script = Scripted::new(&[Ok("no"), Ok("still no")]);
    let out = ConsultAdvisor(advisory(&script))
        .execute(&json!({"question": "q", "facts": []}), ".")
        .await;
    assert!(out.is_error && out.content.contains("could not be reached"));
}

#[tokio::test]
async fn need_facts_rounds_end_at_the_fourth_and_on_repeated_needs() {
    let need = |n: &str| format!(r#"{{"verdict":"need_facts","needs":["{n}"]}}"#);
    let (n1, n2, n3, n4) = (need("a"), need("b"), need("c"), need("d"));
    let script = Scripted::new(&[Ok(&n1), Ok(&n2), Ok(&n3), Ok(&n4)]);
    let tool = ConsultAdvisor(advisory(&script));
    let args = json!({"question": "q", "facts": []});
    for _ in 0..3 {
        assert!(
            tool.execute(&args, ".")
                .await
                .content
                .contains("call consult_advisor again")
        );
    }
    assert!(
        tool.execute(&args, ".")
            .await
            .content
            .contains("discussion is closed")
    );

    let (same1, same2) = (need("x"), need("x"));
    let script = Scripted::new(&[Ok(&same1), Ok(&same2)]);
    let tool = ConsultAdvisor(advisory(&script));
    assert!(tool.execute(&args, ".").await.content.contains("again"));
    assert!(
        tool.execute(&args, ".")
            .await
            .content
            .contains("discussion is closed")
    );
}

#[tokio::test]
async fn a_plan_is_marked_reviewed_open_or_not_reviewed_and_never_blocks() {
    let plan = json!({"plan": "1. add a table"});
    let approved = PresentPlan(advisory(&Scripted::new(&[Ok(APPROVE)])))
        .execute(&plan, ".")
        .await;
    assert!(approved.content.starts_with("REVIEWED") && !approved.is_error);

    let open = PresentPlan(advisory(&Scripted::new(&[Ok(REVISE)])))
        .execute(&plan, ".")
        .await;
    assert!(open.content.contains("OPEN POINTS") && open.content.contains("no index"));

    let down = PresentPlan(advisory(&Scripted::new(&[Err("no key")])))
        .execute(&plan, ".")
        .await;
    assert!(down.content.starts_with("NOT REVIEWED") && !down.is_error);
    assert!(down.details.is_some());
}

#[tokio::test]
async fn the_tools_refuse_empty_arguments() {
    let a = advisory(&Scripted::new(&[]));
    assert!(
        ConsultAdvisor(a.clone())
            .execute(&json!({"facts": []}), ".")
            .await
            .is_error
    );
    assert!(
        PresentPlan(a)
            .execute(&json!({"plan": "  "}), ".")
            .await
            .is_error
    );
}

#[test]
fn what_the_agent_hands_over_is_bounded() {
    let facts: Vec<String> = (0..50).map(|_| "f".repeat(5_000)).collect();
    let text = instruction(&"q".repeat(10_000), &facts, Some(&"d".repeat(100_000)));
    assert!(text.chars().count() < MAX_QUESTION + MAX_FACTS * (MAX_FACT + 4) + MAX_DRAFT + 1_500);
}

#[tokio::test]
async fn after_two_failures_in_a_row_the_advisor_is_not_asked_again() {
    let script = Scripted::new(&[Err("down"), Err("down"), Ok(APPROVE)]);
    let a = advisory(&script);
    for _ in 0..2 {
        assert!(matches!(
            a.round("q", &[], None).await,
            Outcome::Unavailable(_)
        ));
    }
    let third = a.round("q", &[], None).await;
    assert!(matches!(&third, Outcome::Unavailable(why) if why == GIVEN_UP));
    assert_eq!(
        script.seen.lock().unwrap().len(),
        2,
        "the third was never sent"
    );
}

#[tokio::test]
async fn a_success_clears_the_count() {
    let script = Scripted::new(&[Err("down"), Ok(APPROVE), Err("down"), Err("down")]);
    let a = advisory(&script);
    assert!(matches!(
        a.round("q", &[], None).await,
        Outcome::Unavailable(_)
    ));
    assert!(matches!(a.round("q", &[], None).await, Outcome::Heard(_)));
    assert!(matches!(
        a.round("q", &[], None).await,
        Outcome::Unavailable(_)
    ));
    assert!(!a.breaker.open());
}

struct Hangs;

#[async_trait]
impl Counsel for Hangs {
    async fn answer(&self, _: Option<String>, _: Vec<Message>) -> Result<String, String> {
        std::future::pending().await
    }
}

#[tokio::test(start_paused = true)]
async fn a_model_that_never_answers_is_given_up_on_at_the_deadline() {
    let a = Advisory::new(Arc::new(Hangs));
    let began = tokio::time::Instant::now();
    let out = a.round("q", &[], None).await;
    assert!(matches!(&out, Outcome::Unavailable(why) if why.contains("in time")));
    assert_eq!(began.elapsed(), ROUND_DEADLINE);
}
