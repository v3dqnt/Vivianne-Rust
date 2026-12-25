use super::*;

fn schema() -> Value {
    json!({ "type": "object", "properties": {
        "path": { "type": "string" }, "depth": { "type": "integer" }, "hidden": { "type": "boolean" },
        "new_string": { "type": "string" },
        "files": { "type": "array", "items": { "type": "object", "properties": { "path": { "type": "string" }, "note": { "type": "string" } }, "required": ["path"] } }
    }, "required": ["path"] })
}

#[test]
fn blank_optional_arguments_are_left_out_and_nothing_that_means_something_is() {
    let sent = json!({ "path": "", "depth": null, "hidden": " ", "extra": "", "new_string": "" });
    assert_eq!(
        tidy(&schema(), &sent),
        json!({ "path": "", "new_string": "" })
    );
    let whole = json!({ "path": "a", "depth": 0, "hidden": false, "files": [] });
    assert_eq!(tidy(&schema(), &whole), whole);
}

#[test]
fn a_value_is_read_as_the_type_its_schema_asks_for() {
    let sent = json!({ "path": "12", "depth": "3", "hidden": "True", "files": ["a.pdf", { "path": "b", "note": "" }] });
    assert_eq!(
        tidy(&schema(), &sent),
        json!({ "path": "12", "depth": 3, "hidden": true, "files": [{ "path": "a.pdf" }, { "path": "b" }] })
    );
    let listed = json!({ "path": "a", "files": "[\"x\"]" });
    assert_eq!(tidy(&schema(), &listed)["files"], json!([{ "path": "x" }]));
    assert_eq!(
        tidy(&schema(), &json!("{\"path\":\"a\"}")),
        json!({ "path": "a" })
    );
}

#[test]
fn what_cannot_be_read_stays_as_it_was_sent_for_the_check_to_refuse() {
    let sent = json!({ "path": 5, "depth": "many", "hidden": "maybe" });
    assert_eq!(tidy(&schema(), &sent), sent);
    assert!(crate::validate::invalid_arguments(&schema(), &tidy(&schema(), &sent)).is_some());
}

#[test]
fn every_tool_may_say_why_and_a_tool_that_has_its_own_why_keeps_it() {
    let mut plain = json!({ "type": "object", "properties": { "path": { "type": "string" } } });
    with_why(&mut plain);
    assert_eq!(plain["properties"][WHY]["type"], "string");
    assert!(plain.get("required").is_none(), "it is never required");

    let mut own = json!({ "type": "object", "properties": { "why": { "type": "number" } } });
    with_why(&mut own);
    assert_eq!(own["properties"][WHY]["type"], "number");

    // A schema with no properties is left as it is.
    let mut none = json!({ "type": "object" });
    with_why(&mut none);
    assert_eq!(none, json!({ "type": "object" }));
}

#[test]
fn the_checks_against_a_schema_do_not_see_the_reason() {
    let args = json!({ "path": "a.txt", "why": "to see the config" });
    assert_eq!(without_why(&args), json!({ "path": "a.txt" }));
    assert_eq!(without_why(&json!("text")), json!("text"));
}
