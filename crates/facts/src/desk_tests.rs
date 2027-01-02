#![allow(clippy::unwrap_used)]

use super::*;
use serde_json::json;

fn heard(lines: &[&str]) -> Heard {
    Heard {
        lines: lines.iter().map(|l| (*l).to_owned()).collect(),
        answered: Vec::new(),
    }
}

#[test]
fn what_was_typed_is_the_persons_and_what_a_page_says_is_not() {
    let m = Memory::fresh().unwrap();
    let args = json!({"text": "The user works at Acme", "about": "me", "slot": "works_at", "value": "Acme"});
    let page = remember(&m, &args, &heard(&["read this page for me"])).unwrap();
    assert!(page.text.contains("read somewhere"), "{}", page.text);
    let own = remember(&m, &args, &heard(&["I work at Acme now"])).unwrap();
    assert!(own.fact.is_some());
    assert!(
        beside(&m, "hello", "", None, true)
            .unwrap()
            .standing
            .contains("Acme")
    );
}

#[test]
fn two_of_one_name_are_asked_about_and_the_answer_waits_for_the_person() {
    let m = Memory::fresh().unwrap();
    for (text, value, which) in [
        ("Priya is my sister", "sister", "my sister"),
        ("Priya is my manager", "manager", "my manager"),
    ] {
        let args = json!({"text": text, "about": "Priya", "slot": "relationship", "value": value, "which": which});
        remember(&m, &args, &heard(&[text])).unwrap();
    }
    let args = json!({"text": "Priya's birthday is May 3", "about": "Priya", "slot": "birthday", "value": "May 3"});
    let held = remember(&m, &args, &heard(&["priya's birthday is may 3"])).unwrap();
    let gap = held.asks.unwrap();
    let settle = json!({"id": short(&gap), "reply": "1"});
    assert!(answer(&m, &settle, &heard(&[])).unwrap().failed);
    let spoke = Heard {
        answered: vec![gap],
        ..heard(&["my sister"])
    };
    assert!(!answer(&m, &settle, &spoke).unwrap().failed);
    let found = recall(&m, &json!({"query": "when is my sister's birthday"})).unwrap();
    assert!(found.text.contains("May 3"), "{}", found.text);
}

#[test]
fn what_was_noted_comes_back_elsewhere_and_what_is_forgotten_does_not() {
    let m = Memory::fresh().unwrap();
    note(
        &m,
        Some("one"),
        "how do we release the kiosk?",
        "Tag, then publish.",
    )
    .unwrap();
    let there = beside(&m, "release the kiosk again", "", Some("two"), false).unwrap();
    assert!(there.recalled.contains("kiosk?"));
    assert_eq!(
        beside(&m, "release the kiosk again", "", Some("one"), false)
            .unwrap()
            .recalled,
        ""
    );
    let saved = remember(
        &m,
        &json!({"text": "The user likes jasmine tea", "about": "me", "slot": "likes", "value": "jasmine tea"}),
        &heard(&["i like jasmine tea"]),
    )
    .unwrap();
    forget(&m, &json!({"id": saved.fact.unwrap()})).unwrap();
    let after = recall(&m, &json!({"query": "do I like jasmine tea"})).unwrap();
    assert!(!after.text.contains("jasmine tea ("), "{}", after.text);
}

/// 01:00 on 25 December in India is still the 24th in UTC.
const ONE_AT_NIGHT: i64 = 1_798_140_600_000;
const HOUR: i64 = 3_600_000;

#[test]
fn yesterday_is_the_persons_and_not_the_servers() {
    let m = Memory::fresh().unwrap();
    let noted = |at, asked: &str| {
        when::during(at, 330, || note(&m, None, asked, "done")).unwrap();
    };
    noted(ONE_AT_NIGHT - 3 * HOUR, "paint the kiosk");
    noted(ONE_AT_NIGHT, "sand the kiosk");
    let m = Memory::from_bytes(&m.to_bytes().unwrap()).unwrap();
    let found = recall(&m, &json!({"query": "kiosk"})).unwrap().text;
    assert!(found.contains("2026-12-24] Asked: paint"), "{found}");
    assert!(found.contains("2026-12-25] Asked: sand"), "{found}");
    let did = |at, what: &str| {
        let args =
            json!({"text": format!("The user {what}"), "about": "me", "slot": null, "value": what});
        when::during(at, 330, || remember(&m, &args, &heard(&[]))).unwrap();
    };
    did(ONE_AT_NIGHT - 3 * HOUR, "planted basil");
    did(ONE_AT_NIGHT - 48 * HOUR, "fixed a fence");
    let found = when::during(ONE_AT_NIGHT, 330, || {
        recall(&m, &json!({"query": "what did I do yesterday"}))
    });
    let found = found.unwrap().text;
    assert!(
        found.contains("basil") && !found.contains("fence"),
        "{found}"
    );
}

#[test]
fn what_was_forgotten_is_nowhere_and_an_old_copy_does_not_bring_it_back() {
    let m = Memory::fresh().unwrap();
    let args = json!({"text": "The user likes xylophones", "about": "me", "slot": "likes", "value": "xylophones"});
    let own = heard(&["i like xylophones"]);
    let at = ONE_AT_NIGHT;
    let tell = |at| when::during(at, 330, || remember(&m, &args, &own)).unwrap();
    let jot = |at| when::during(at, 330, || note(&m, None, "xylophones, again?", "ok")).unwrap();
    let id = tell(at).fact.unwrap();
    jot(at);
    learn(&m, &json!([args]), &own.lines).unwrap();
    when::during(at + HOUR, 330, || forget(&m, &json!({"id": id}))).unwrap();
    let bytes = m.conn().serialize(rusqlite::DatabaseName::Main).unwrap();
    let bytes = String::from_utf8_lossy(&bytes).to_lowercase();
    assert!(!bytes.contains("xylophon"));
    // What a device held on to from before is turned away; what is said again since is not.
    assert!(tell(at + 1).failed);
    assert!(!jot(at + 1));
    assert!(tell(at + 2 * HOUR).fact.is_some());
    assert!(jot(at + 2 * HOUR));
}

#[test]
fn what_was_erased_stays_erased() {
    let m = Memory::fresh().unwrap();
    let args = json!({"text": "Zubin lives in Leeds", "about": "Zubin", "slot": "lives_in", "value": "Leeds"});
    m.did("list-0001", "[1]", ONE_AT_NIGHT).unwrap();
    let empty = when::during(ONE_AT_NIGHT, 0, || m.emptied()).unwrap();
    assert_eq!(empty.done("list-0001").unwrap().as_deref(), Some("[]"));
    let old = when::during(ONE_AT_NIGHT - HOUR, 0, || {
        remember(&empty, &args, &heard(&[]))
    });
    assert!(old.unwrap().failed);
    let new = when::during(ONE_AT_NIGHT + HOUR, 0, || {
        remember(&empty, &args, &heard(&[]))
    });
    assert!(new.unwrap().fact.is_some());
}

#[test]
fn what_was_just_saved_is_not_learned_again_in_other_words() {
    let m = Memory::fresh().unwrap();
    let own = heard(&["my name is Ada", "I drink coffee"]);
    let name =
        json!({"text": "The user's name is Ada", "about": "me", "slot": "name", "value": "Ada"});
    remember(&m, &name, &own).unwrap();
    let again = json!([{"text": "my name is Ada", "about": "me"}, {"text": "The user drinks coffee", "about": "me"}]);
    assert_eq!(learn(&m, &again, &own.lines).unwrap(), 1);
    // The opposite is news, and so is the same of somebody else.
    let news = json!([{"text": "The user never drinks coffee", "about": "me"}, {"text": "Oriel drinks coffee", "about": "Oriel"}]);
    assert_eq!(
        learn(
            &m,
            &news,
            &["I never drink coffee, Oriel drinks coffee".to_owned()]
        )
        .unwrap(),
        2
    );
}
