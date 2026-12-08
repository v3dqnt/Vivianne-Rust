use super::*;
use crate::types::{AnswerItem, AskOption};

fn option(label: &str) -> AskOption {
    AskOption {
        label: label.to_owned(),
        description: None,
        diagram: None,
    }
}

fn question(id: &str) -> Question {
    Question {
        id: id.to_owned(),
        question: "Which database?".to_owned(),
        detail: None,
        header: None,
        options: Some(vec![option("Postgres"), option("SQLite")]),
        multi_select: None,
        intent: None,
        diagram: None,
    }
}

fn reply(id: &str, selected: &[&str], custom: Option<&str>) -> Answer {
    Answer {
        answers: vec![AnswerItem {
            id: id.to_owned(),
            selected: selected.iter().map(|s| (*s).to_owned()).collect(),
            custom: custom.map(str::to_owned),
        }],
    }
}

fn refused(questions: &[Question]) -> String {
    check_questions(questions).expect_err("should be refused")
}

#[test]
fn a_plain_question_with_options_passes() {
    assert_eq!(check_questions(&[question("db")]), Ok(()));
}

#[test]
fn the_number_of_questions_and_options_is_bounded() {
    assert!(refused(&[]).contains("1 to 4"));
    let five: Vec<Question> = (0..5).map(|n| question(&format!("q{n}"))).collect();
    assert!(refused(&five).contains("1 to 4"));
    let mut one = question("db");
    one.options = Some(vec![option("only")]);
    assert!(refused(&[one]).contains("2 to 6"));
    let mut many = question("db");
    many.options = Some((0..7).map(|n| option(&format!("o{n}"))).collect());
    assert!(refused(&[many]).contains("2 to 6"));
}

#[test]
fn ids_and_labels_must_be_unique_and_texts_within_their_limits() {
    assert!(refused(&[question("a"), question("a")]).contains("twice"));
    let mut dup = question("a");
    dup.options = Some(vec![option("x"), option("x")]);
    assert!(refused(&[dup]).contains("twice"));
    let mut long = question("a");
    long.question = "x".repeat(301);
    assert!(refused(&[long]).contains("301"));
    let mut blank = question("a");
    blank.question = "  ".to_owned();
    assert!(refused(&[blank]).contains("must not be empty"));
}

#[test]
fn multi_select_needs_options_and_a_question_may_have_none() {
    let mut written = question("a");
    written.options = None;
    assert_eq!(check_questions(&[written.clone()]), Ok(()));
    written.multi_select = Some(true);
    assert!(refused(&[written]).contains("multiSelect needs options"));
}

#[test]
fn an_intent_must_name_options_that_exist() {
    let mut review = question("plan");
    review.intent = Some(Intent::PlanReview {
        approve: "Go".to_owned(),
        call_id: None,
    });
    assert!(refused(&[review.clone()]).contains("not one of the options"));
    review.intent = Some(Intent::PlanReview {
        approve: "Postgres".to_owned(),
        call_id: None,
    });
    assert_eq!(check_questions(&[review]), Ok(()));
    let mut approval = question("run");
    approval.intent = Some(Intent::Approval {
        approve: "Postgres".to_owned(),
        reject: "Postgres".to_owned(),
        always: None,
        subject: None,
    });
    assert!(refused(&[approval]).contains("different options"));
}

#[test]
fn an_answer_must_fit_its_questions() {
    let questions = [question("db")];
    assert_eq!(
        check_answer(&questions, &reply("db", &["Postgres"], None)),
        Ok(())
    );
    assert!(
        check_answer(&questions, &reply("db", &["Mongo"], None))
            .unwrap_err()
            .contains("not one of")
    );
    assert!(
        check_answer(&questions, &reply("other", &["Postgres"], None))
            .unwrap_err()
            .contains("exactly one")
    );
    assert!(
        check_answer(&questions, &reply("db", &["Postgres", "SQLite"], None))
            .unwrap_err()
            .contains("only one")
    );
    assert!(
        check_answer(
            &questions,
            &Answer {
                answers: Vec::new()
            }
        )
        .unwrap_err()
        .contains("expected 1")
    );
}

#[test]
fn skipping_and_writing_your_own_are_answers() {
    let questions = [question("db")];
    assert_eq!(check_answer(&questions, &reply("db", &[], None)), Ok(()));
    assert_eq!(
        check_answer(&questions, &reply("db", &[], Some("DuckDB"))),
        Ok(())
    );
    // For a single choice the written answer replaces the choice; both together are refused.
    assert!(
        check_answer(&questions, &reply("db", &["Postgres"], Some("DuckDB")))
            .unwrap_err()
            .contains("replaces")
    );
    let mut multi = question("db");
    multi.multi_select = Some(true);
    assert_eq!(
        check_answer(
            &[multi],
            &reply("db", &["Postgres", "SQLite"], Some("and DuckDB"))
        ),
        Ok(())
    );
}

#[test]
fn an_approval_takes_no_written_answer() {
    let mut approval = question("run");
    approval.intent = Some(Intent::Approval {
        approve: "Postgres".to_owned(),
        reject: "SQLite".to_owned(),
        always: None,
        subject: None,
    });
    assert!(
        check_answer(&[approval], &reply("run", &[], Some("sure")))
            .unwrap_err()
            .contains("no written answer")
    );
}
