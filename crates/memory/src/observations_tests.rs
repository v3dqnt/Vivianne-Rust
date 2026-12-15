//! Tests for `observations.rs`.

use super::*;
use serde_json::json;

fn db() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch(
        "CREATE TABLE memories (id TEXT PRIMARY KEY, kind TEXT, text TEXT, updated_at INTEGER, invalid_at INTEGER, archived_at INTEGER, stale INTEGER NOT NULL DEFAULT 0);",
    )
    .unwrap();
    init(&c).unwrap();
    c
}
fn mem(c: &Connection, id: &str, kind: &str, text: &str) {
    c.execute(
        "INSERT INTO memories (id, kind, text) VALUES (?1, ?2, ?3)",
        params![id, kind, text],
    )
    .unwrap();
}

#[test]
fn a_close_fact_attaches_and_anything_else_goes_to_the_model() {
    assert_eq!(route(Some(0.95)), Route::Attach);
    assert_eq!(route(Some(ATTACH_SIM)), Route::Attach);
    assert_eq!(route(Some(0.89)), Route::Judge);
    assert_eq!(
        route(None),
        Route::Judge,
        "no observations yet: facts can still add up to one"
    );
}

#[test]
fn operations_are_read_by_the_numbers_they_were_shown() {
    let ops = parse_ops(
        &json!([
            {"op": "attach", "fact": 1, "observation": "o2"},
            {"op": "REFINE", "observation": 1, "text": "Prefers Neovim; used to prefer Sublime Text", "facts": [2, "f3", 2]},
            {"op": "CREATE", "text": "Ships on Fridays", "facts": [1, 3]},
        ]),
        3,
        2,
    );
    assert_eq!(
        ops,
        vec![
            Op::Attach {
                fact: 0,
                observation: 1
            },
            Op::Refine {
                observation: 0,
                text: "Prefers Neovim; used to prefer Sublime Text".to_string(),
                facts: vec![1, 2]
            },
            Op::Create {
                text: "Ships on Fridays".to_string(),
                facts: vec![0, 2]
            },
        ]
    );
}

#[test]
fn a_belief_needs_two_facts_and_nothing_malformed_gets_through() {
    let ops = parse_ops(
        &json!([
            {"op": "CREATE", "text": "One remark", "facts": [1]},
            {"op": "CREATE", "text": "Same fact twice", "facts": [1, 1]},
            {"op": "CREATE", "text": "", "facts": [1, 2]},
            {"op": "CREATE", "text": "Cites facts that were not shown", "facts": [8, 9]},
            {"op": "ATTACH", "fact": 1, "observation": 5},
            {"op": "REFINE", "observation": 1, "text": "x".repeat(401)},
            {"op": "DELETE", "fact": 1},
            "nonsense",
        ]),
        3,
        2,
    );
    assert!(ops.is_empty(), "{ops:?}");
    assert!(
        parse_ops(&json!({"op": "CREATE"}), 3, 2).is_empty(),
        "not a list"
    );
}

#[test]
fn a_secret_in_an_observation_is_redacted_before_it_is_kept() {
    let key = format!(
        "sk-{}",
        "Ab3dE6gH9jK2mN5pQ8sT1vW4yZ7"
            .chars()
            .take(26)
            .collect::<String>()
    );
    let ops = parse_ops(
        &json!([{"op": "CREATE", "text": format!("Uses {key} for the api"), "facts": [1, 2]}]),
        2,
        0,
    );
    match &ops[0] {
        Op::Create { text, .. } => {
            assert!(text.contains("[REDACTED:openai_key]") && !text.contains(&key))
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn evidence_counts_each_fact_once() {
    let c = db();
    mem(&c, "o1", "observation", "Prefers dark themes");
    attach(&c, "o1", "f1").unwrap();
    attach(&c, "o1", "f2").unwrap();
    attach(&c, "o1", "f1").unwrap();
    assert_eq!(proof_count(&c, "o1"), 2);
}

#[test]
fn refining_keeps_what_it_used_to_say_and_a_repeat_changes_nothing() {
    let c = db();
    mem(&c, "o1", "observation", "Prefers Sublime Text");
    refine(&c, "o1", "Prefers Neovim; used to prefer Sublime Text", 50).unwrap();
    refine(&c, "o1", "Prefers Neovim; used to prefer Sublime Text", 60).unwrap();
    refine(&c, "o1", "Prefers Helix; used to prefer Neovim", 70).unwrap();
    assert_eq!(
        history(&c, "o1"),
        vec![
            "Prefers Sublime Text",
            "Prefers Neovim; used to prefer Sublime Text"
        ]
    );
    let now: String = c
        .query_row("SELECT text FROM memories WHERE id = 'o1'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(now, "Prefers Helix; used to prefer Neovim");
    assert!(refine(&c, "nope", "x", 1).is_err());
    mem(&c, "f9", "fact", "a fact, not an observation");
    assert!(
        refine(&c, "f9", "rewritten", 1).is_err(),
        "a fact is never rewritten by this module"
    );
}

#[test]
fn an_observation_goes_stale_when_its_evidence_does_and_recovers() {
    let c = db();
    mem(&c, "o1", "observation", "Uses Vite");
    mem(&c, "f1", "fact", "Uses Vite for the app");
    mem(&c, "f2", "fact", "Vite dev server is on 1420");
    attach(&c, "o1", "f1").unwrap();
    attach(&c, "o1", "f2").unwrap();
    assert_eq!(refresh_stale(&c).unwrap(), 0);
    c.execute("UPDATE memories SET invalid_at = 9 WHERE id = 'f1'", [])
        .unwrap();
    assert_eq!(refresh_stale(&c).unwrap(), 1);
    c.execute("UPDATE memories SET invalid_at = NULL WHERE id = 'f1'", [])
        .unwrap();
    assert_eq!(
        refresh_stale(&c).unwrap(),
        0,
        "the flag clears with the cause"
    );
}

#[test]
fn the_prompt_numbers_what_it_shows() {
    let e = |t: &str| MemoryEntry {
        id: t.into(),
        key: t.into(),
        text: t.into(),
        kind: "fact".into(),
        session_id: None,
        created_at: 0,
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    };
    let p = prompt_for(
        &[e("likes tea"), e("likes green tea")],
        &[vec![0], vec![]],
        &[e("Drinks tea")],
    );
    assert_eq!(
        p,
        "FACT 1: likes tea\n  NEAR OBSERVATION 1\nFACT 2: likes green tea\n\nOBSERVATION 1: Drinks tea\n"
    );
}
