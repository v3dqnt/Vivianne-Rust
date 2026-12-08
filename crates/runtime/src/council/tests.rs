use std::sync::Mutex;

use serde_json::json;
use vivianne_core::{Message, Role};
use vivianne_tools::Tool;

use super::*;
use crate::advisor::Counsel;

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

#[async_trait::async_trait]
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

fn council(replies: [&[Result<&str, &str>]; 3]) -> (Arc<Council>, Vec<Arc<Scripted>>) {
    let scripts: Vec<Arc<Scripted>> = replies.iter().map(|r| Scripted::new(r)).collect();
    let members = scripts
        .iter()
        .zip(["anthropic claude", "openai gpt", "codex-acp"])
        .map(|(s, name)| (name.to_owned(), s.clone() as Arc<dyn Counsel>))
        .collect();
    let c = Council::new(members);
    c.see(
        Some("SYSTEM".into()),
        &[Message::new(Role::User, "build it")],
    );
    (c, scripts)
}

const APPROVE: &str = r#"{"verdict":"approve"}"#;
const REVISE: &str = r#"{"verdict":"revise","points":["the schema has no index"]}"#;

#[tokio::test]
async fn every_member_sees_the_same_prefix_and_the_majority_decides() {
    let (c, scripts) = council([&[Ok(APPROVE)], &[Ok(APPROVE)], &[Ok(REVISE)]]);
    let out = CouncilReview(c)
        .execute(
            &json!({"question": "ship this?", "facts": ["one user (README)"]}),
            ".",
        )
        .await;
    assert!(
        !out.is_error && out.content.contains("approve"),
        "{}",
        out.content
    );
    assert!(out.content.contains("[codex-acp] the schema has no index"));
    let firsts: Vec<_> = scripts
        .iter()
        .map(|s| {
            let seen = s.seen.lock().unwrap();
            (seen[0].0.clone(), seen[0].1[0].text.clone())
        })
        .collect();
    assert!(firsts.iter().all(|f| *f == firsts[0]));
    assert_eq!(firsts[0].0.as_deref(), Some("SYSTEM"));
    assert_eq!(firsts[0].1, "build it");
}

#[tokio::test]
async fn one_member_down_still_lets_the_council_decide_two_down_makes_it_unavailable() {
    let (c, _) = council([&[Ok(APPROVE)], &[Err("no key")], &[Ok(APPROVE)]]);
    let out = CouncilReview(c)
        .execute(&json!({"question": "q", "facts": []}), ".")
        .await;
    assert!(!out.is_error && out.content.contains("approve"));

    let (c, _) = council([&[Ok(APPROVE)], &[Err("down")], &[Err("not installed")]]);
    let out = CouncilReview(c)
        .execute(&json!({"question": "q", "facts": []}), ".")
        .await;
    assert!(
        out.is_error
            && out.content.contains("could not be reached")
            && out.content.contains("not installed")
    );
}

#[tokio::test]
async fn a_split_vote_is_a_revise_with_everyones_points_and_never_blocks() {
    let (c, _) = council([&[Ok(REVISE)], &[Ok(REVISE)], &[Ok(APPROVE)]]);
    let out = CouncilReview(c)
        .execute(&json!({"question": "q", "facts": []}), ".")
        .await;
    assert!(
        !out.is_error
            && out.content.contains("revise")
            && out.content.contains("[anthropic claude]")
    );
}

#[tokio::test]
async fn the_tool_refuses_an_empty_question() {
    let (c, _) = council([&[], &[], &[]]);
    assert!(
        CouncilReview(c)
            .execute(&json!({"facts": []}), ".")
            .await
            .is_error
    );
}
