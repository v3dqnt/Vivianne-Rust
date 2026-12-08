use std::sync::{Arc, Mutex};

use super::*;
use crate::types::Pending;

fn args() -> Value {
    json!({ "questions": [{
        "id": "db",
        "question": "Which database?",
        "options": [
            { "label": "Postgres", "description": "Shared, needs a server" },
            { "label": "SQLite", "diagram": { "nodes": [{ "id": "app", "label": "App" }, { "id": "file", "label": "One file", "kind": "store" }], "edges": [{ "from": "app", "to": "file" }] } }
        ]
    }]})
}

fn watched(broker: &Broker) -> Arc<Mutex<Vec<Pending>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    broker.attach(Some(Arc::new(move |p| sink.lock().unwrap().push(p))));
    seen
}

async fn first(seen: &Arc<Mutex<Vec<Pending>>>) -> Pending {
    for _ in 0..200 {
        if let Some(p) = seen.lock().unwrap().first() {
            return p.clone();
        }
        tokio::task::yield_now().await;
    }
    panic!("never announced");
}

#[tokio::test]
async fn the_answer_comes_back_as_words_the_model_can_use() {
    let broker = Broker::new();
    let seen = watched(&broker);
    let tool = AskTool(broker.clone());
    let call = tokio::spawn(async move { tool.execute(&args(), ".").await });
    let pending = first(&seen).await;
    let reply = Answer {
        answers: vec![crate::types::AnswerItem {
            id: "db".to_owned(),
            selected: vec!["SQLite".to_owned()],
            custom: None,
        }],
    };
    broker.answer(&pending.id, reply).unwrap();
    let result = call.await.unwrap();
    assert!(!result.is_error);
    assert_eq!(result.content, "Which database? (db): SQLite");
}

#[tokio::test]
async fn a_question_that_breaks_a_rule_is_refused_before_anyone_is_asked() {
    let broker = Broker::new();
    let seen = watched(&broker);
    let tool = AskTool(broker);
    let mut bad = args();
    bad["questions"][0]["options"] = json!([{ "label": "only one" }]);
    let result = tool.execute(&bad, ".").await;
    assert!(
        result.is_error && result.content.contains("2 to 6"),
        "{}",
        result.content
    );
    let unknown = tool
        .execute(
            &json!({ "questions": [{ "id": "a", "question": "q", "colour": "red" }] }),
            ".",
        )
        .await;
    assert!(
        unknown.is_error && unknown.content.contains("colour"),
        "{}",
        unknown.content
    );
    assert!(seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn with_nobody_there_the_model_is_told_to_decide() {
    let tool = AskTool(Broker::new());
    let result = tool.execute(&args(), ".").await;
    assert!(
        result.is_error && result.content.contains("Decide for yourself"),
        "{}",
        result.content
    );
}

#[test]
fn the_tool_offers_its_own_definition_and_names_a_long_wait() {
    let tool = AskTool(Broker::new());
    assert_eq!(tool.definition().unwrap()["name"], "ask");
    assert!(tool.timeout().unwrap() > Duration::from_hours(24));
}

#[test]
fn a_skipped_question_reads_as_skipped() {
    let q: Question = serde_json::from_value(json!({ "id": "a", "question": "Why?" })).unwrap();
    let answer = Answer {
        answers: vec![crate::types::AnswerItem {
            id: "a".to_owned(),
            selected: Vec::new(),
            custom: None,
        }],
    };
    assert_eq!(render(&[q], &answer), "Why? (a): skipped");
}
