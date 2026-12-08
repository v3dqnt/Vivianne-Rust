use std::sync::Mutex;

use super::*;
use crate::types::{AnswerItem, AskOption};

fn question() -> Question {
    Question {
        id: "db".to_owned(),
        question: "Which database?".to_owned(),
        detail: None,
        header: None,
        options: Some(vec![
            AskOption {
                label: "Postgres".to_owned(),
                description: None,
                diagram: None,
            },
            AskOption {
                label: "SQLite".to_owned(),
                description: None,
                diagram: None,
            },
        ]),
        multi_select: None,
        intent: None,
        diagram: None,
    }
}

fn choose(label: &str) -> Answer {
    Answer {
        answers: vec![AnswerItem {
            id: "db".to_owned(),
            selected: vec![label.to_owned()],
            custom: None,
        }],
    }
}

/// A broker whose announcements land in the returned list.
fn watched() -> (Broker, Arc<Mutex<Vec<Pending>>>) {
    let broker = Broker::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    broker.attach(Some(Arc::new(move |p| sink.lock().unwrap().push(p))));
    (broker, seen)
}

async fn announced(seen: &Arc<Mutex<Vec<Pending>>>, n: usize) -> Pending {
    for _ in 0..200 {
        if let Some(p) = seen.lock().unwrap().get(n - 1) {
            return p.clone();
        }
        tokio::task::yield_now().await;
    }
    panic!("question {n} was never announced");
}

#[tokio::test]
async fn a_question_waits_for_its_answer_and_is_gone_once_answered() {
    let (broker, seen) = watched();
    let asking = tokio::spawn({
        let broker = broker.clone();
        async move { broker.ask(vec![question()]).await }
    });
    let pending = announced(&seen, 1).await;
    assert_eq!(broker.open().len(), 1);
    broker.answer(&pending.id, choose("SQLite")).unwrap();
    assert_eq!(asking.await.unwrap(), Ok(choose("SQLite")));
    assert!(broker.open().is_empty());
    assert!(broker.answer(&pending.id, choose("SQLite")).is_err());
}

#[tokio::test]
async fn a_wrong_answer_is_refused_and_the_question_stays_open() {
    let (broker, seen) = watched();
    let asking = tokio::spawn({
        let broker = broker.clone();
        async move { broker.ask(vec![question()]).await }
    });
    let pending = announced(&seen, 1).await;
    assert!(broker.answer(&pending.id, choose("Mongo")).is_err());
    assert_eq!(broker.open().len(), 1);
    broker.answer(&pending.id, choose("Postgres")).unwrap();
    assert!(asking.await.unwrap().is_ok());
}

#[tokio::test]
async fn nobody_there_means_no_question_is_asked() {
    let broker = Broker::new();
    assert_eq!(
        broker.ask(vec![question()]).await,
        Err(Refusal::NobodyThere)
    );
    let (broker, seen) = watched();
    broker.attach(None);
    assert_eq!(
        broker.ask(vec![question()]).await,
        Err(Refusal::NobodyThere)
    );
    assert!(seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_withdrawn_or_abandoned_question_leaves_nothing_open() {
    let (broker, seen) = watched();
    let asking = tokio::spawn({
        let broker = broker.clone();
        async move { broker.ask(vec![question()]).await }
    });
    let pending = announced(&seen, 1).await;
    broker.withdraw(&pending.id);
    assert_eq!(asking.await.unwrap(), Err(Refusal::Withdrawn));
    // A run that is stopped drops the waiting call: the question goes with it.
    let abandoned = tokio::spawn({
        let broker = broker.clone();
        async move { broker.ask(vec![question()]).await }
    });
    announced(&seen, 2).await;
    abandoned.abort();
    let _ = abandoned.await;
    assert!(broker.open().is_empty());
}

#[tokio::test]
async fn only_three_questions_are_asked_in_a_turn_and_a_new_turn_starts_again() {
    let (broker, seen) = watched();
    for n in 1..=MAX_ASKS_PER_TURN {
        let b = broker.clone();
        tokio::spawn(async move { b.ask(vec![question()]).await });
        let p = announced(&seen, n).await;
        broker.answer(&p.id, choose("Postgres")).unwrap();
    }
    assert_eq!(broker.ask(vec![question()]).await, Err(Refusal::TooMany));
    // A new turn counts from nothing again.
    let again_seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&again_seen);
    broker.attach(Some(Arc::new(move |p| sink.lock().unwrap().push(p))));
    let b = broker.clone();
    let again = tokio::spawn(async move { b.ask(vec![question()]).await });
    announced(&again_seen, 1).await;
    again.abort();
}
