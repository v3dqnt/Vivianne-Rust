//! Things that are easily taken for one another.

use super::*;

fn thing(name: &str, kind: &str, slot: &str, value: &str, text: &str) -> New {
    let mut new = of(name, None, slot, value, text);
    new.about = About::Named {
        name: name.into(),
        kind: kind.into(),
        hint: None,
    };
    new
}

#[test]
fn a_dog_and_a_company_of_one_name_are_two() {
    let m = memory();
    for new in [
        thing("Apple", "pet", "relationship", "dog", "Apple is my dog"),
        thing(
            "Apple",
            "company",
            "located_in",
            "Cupertino",
            "Apple is in Cupertino",
        ),
        thing(
            "Apple",
            "pet",
            "birthday",
            "July 1",
            "Apple's birthday is July 1",
        ),
    ] {
        m.remember(new).unwrap();
    }
    assert_eq!(m.who("Apple").unwrap().len(), 2);
    let dog = texts(&m, "when is my dog's birthday");
    assert_eq!(dog[0], "Apple's birthday is July 1");
    assert!(!dog.iter().any(|t| t.contains("Cupertino")), "{dog:?}");
}

#[test]
fn what_is_asked_of_one_is_not_answered_with_anothers() {
    let m = memory();
    for new in [
        thing(
            "Amaan",
            "person",
            "relationship",
            "roommate",
            "Amaan is my roommate",
        ),
        thing(
            "Aman",
            "person",
            "phone",
            "90000 22222",
            "Aman's number is 90000 22222, he said at Amaan's place",
        ),
    ] {
        m.remember(new).unwrap();
    }
    let ask = Ask {
        request: "what is Amaan's phone number",
        limit: 5,
        as_of: None,
    };
    let found = m.recall(&ask).unwrap();
    assert!(
        !found.hits.iter().any(|h| h.text.contains("90000")),
        "{found:?}"
    );
    assert_eq!(
        found.missing.as_deref(),
        Some("What is Amaan's phone number?")
    );
    assert!(texts(&m, "what is Aman's number")[0].contains("90000"));
}

/// Saves what a model sent, through the same reading of its arguments the tool uses.
fn sent(m: &Memory, args: &serde_json::Value) {
    let mut new = crate::shape::parse(args).unwrap().new;
    new.source = Source::Said;
    m.remember(new).unwrap();
}

#[test]
fn a_word_of_going_elsewhere_in_the_request_does_not_make_a_name_a_place() {
    let m = memory();
    for new in [
        thing(
            "Jordan",
            "person",
            "relationship",
            "manager",
            "Jordan is my manager",
        ),
        thing(
            "Jordan",
            "place",
            "located_in",
            "Middle East",
            "Jordan is in the Middle East",
        ),
    ] {
        m.remember(new).unwrap();
    }
    for request in [
        "go ahead and send the draft to Jordan",
        "I've been meaning to write to Jordan",
        "move my 1:1 to Jordan",
        "drive to Jordan's house",
    ] {
        assert_eq!(
            texts(&m, request).first().map(String::as_str),
            Some("Jordan is my manager"),
            "{request}"
        );
    }
    for request in ["when did I go to Jordan", "a flight to Jordan"] {
        assert_eq!(
            texts(&m, request),
            ["Jordan is in the Middle East"],
            "{request}"
        );
    }
}

#[test]
fn working_at_apple_is_the_company_whatever_the_dog_is_called() {
    for dog_first in [true, false] {
        let m = memory();
        let dog = || thing("Apple", "pet", "relationship", "dog", "Apple is my dog");
        let work = || me("works_at", "Apple", "I work at Apple");
        for new in if dog_first {
            [dog(), work()]
        } else {
            [work(), dog()]
        } {
            m.remember(new).unwrap();
        }
        m.remember(thing(
            "Apple",
            "company",
            "located_in",
            "Cupertino",
            "Apple is in Cupertino",
        ))
        .unwrap();
        assert_eq!(m.who("Apple").unwrap().len(), 2, "dog first: {dog_first}");
        let there = texts(&m, "which city do I work in");
        assert!(
            there.contains(&"Apple is in Cupertino".to_owned()),
            "{there:?}"
        );
    }
}

#[test]
fn one_dog_stays_one_however_a_model_names_its_kind() {
    use serde_json::json;
    let dog = |kind: Option<&str>| {
        let mut args = json!({ "text": "Bruno is my dog", "about": "Bruno", "slot": "relationship", "value": "dog" });
        if let Some(kind) = kind {
            args["kind"] = json!(kind);
        }
        args
    };
    let kinds = [
        None,
        Some("pet"),
        Some("thing"),
        Some("dog"),
        Some("person"),
    ];
    for first in kinds {
        for then in [None, Some("pet"), Some("thing"), Some("animal")] {
            let m = memory();
            sent(&m, &dog(first));
            let mut born = json!({ "text": "Bruno's birthday is July 1", "about": "Bruno", "slot": "birthday", "value": "July 1" });
            if let Some(kind) = then {
                born["kind"] = json!(kind);
            }
            sent(&m, &born);
            assert_eq!(m.who("Bruno").unwrap().len(), 1, "{first:?} then {then:?}");
        }
        // And is still not the company of that name.
        let m = memory();
        sent(&m, &dog(first));
        sent(
            &m,
            &json!({ "text": "Bruno is in Oslo", "about": "Bruno", "slot": "located_in", "value": "Oslo", "kind": "company" }),
        );
        assert_eq!(m.who("Bruno").unwrap().len(), 2, "{first:?}");
    }
}

#[test]
fn a_dogs_birthday_is_not_put_on_a_son_of_the_same_name() {
    let m = memory();
    sent(
        &m,
        &serde_json::json!({ "text": "Max is my son", "about": "Max", "slot": "relationship", "value": "son" }),
    );
    sent(
        &m,
        &serde_json::json!({ "text": "Max the dog was born on July 1", "about": "Max", "slot": "birthday", "value": "July 1", "kind": "pet" }),
    );
    assert_eq!(m.who("Max").unwrap().len(), 2);
}

#[test]
fn a_number_is_a_phone_number_only_when_it_is_someones() {
    let m = memory();
    m.remember(me("phone", "98200 33333", "my phone is 98200 33333"))
        .unwrap();
    for request in [
        "change the number of my retries",
        "what is my flight number",
    ] {
        assert!(texts(&m, request).is_empty(), "{request}");
    }
    assert_eq!(texts(&m, "what is my number"), ["my phone is 98200 33333"]);
}
