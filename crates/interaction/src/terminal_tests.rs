use serde_json::json;

use super::*;

fn question(multi: bool) -> Question {
    serde_json::from_value(json!({
        "id": "db", "question": "Which database?", "header": "Storage", "multiSelect": multi,
        "diagram": { "nodes": [{ "id": "a", "label": "App" }, { "id": "b", "label": "DB" }], "edges": [{ "from": "a", "to": "b" }] },
        "options": [{ "label": "Postgres", "description": "Shared" }, { "label": "SQLite" }]
    }))
    .unwrap()
}

#[test]
fn a_question_is_written_with_its_picture_and_numbered_options() {
    let text = show(&question(false));
    assert_eq!(
        text,
        "== Storage ==\nWhich database?\n    [App]\n    [DB]\n    App -> DB\n  1. Postgres - Shared\n  2. SQLite\n"
    );
}

#[test]
fn numbers_pick_options_words_are_their_own_answer_and_empty_skips() {
    let q = question(false);
    assert_eq!(read(&q, "2").unwrap().selected, ["SQLite"]);
    assert_eq!(read(&q, " 1 ").unwrap().selected, ["Postgres"]);
    assert_eq!(
        read(&q, "DuckDB").unwrap().custom.as_deref(),
        Some("DuckDB")
    );
    assert!(read(&q, "").unwrap().skipped());
    assert!(read(&q, "3").unwrap_err().contains("1 to 2"));
    assert!(read(&q, "1,2").unwrap_err().contains("one option"));
    assert_eq!(
        read(&question(true), "1, 2").unwrap().selected,
        ["Postgres", "SQLite"]
    );
}

#[test]
fn a_question_without_options_takes_words_even_when_they_are_digits() {
    let q: Question =
        serde_json::from_value(json!({ "id": "n", "question": "How many?" })).unwrap();
    assert_eq!(read(&q, "12").unwrap().custom.as_deref(), Some("12"));
    assert_eq!(hint(&q), "your answer (empty to skip): ");
}
