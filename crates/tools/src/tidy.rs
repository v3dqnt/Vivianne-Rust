//! A call's arguments made to fit the tool's schema when there is only one thing they can mean, before they are checked,
//! approved and run. Some models fill in every optional argument and leave blank what they do not need; some write a
//! number or a list as text. Refusing such a call costs a whole turn and teaches the model nothing.
//!
//! Only the form is touched: a blank optional argument is left out, and a value is read as the type its schema asks
//! for. Nothing is guessed, and an argument that is required, or whose blank means something, stays as it was sent.
//!
//! The optional `why` every tool takes is here too.

use serde_json::{Map, Value, json};

/// Arguments that are text of the person's files or programs: blank is a value (`edit` with a blank `new_string`
/// deletes).
const TEXT: [&str; 6] = [
    "old_string",
    "new_string",
    "content",
    "text",
    "command",
    "code",
];

/// `args` with the form `schema` asks for.
#[must_use]
pub fn tidy(schema: &Value, args: &Value) -> Value {
    match args {
        Value::Object(sent) => Value::Object(object(schema, sent)),
        // The whole call written as text.
        Value::String(text) => match serde_json::from_str(text) {
            Ok(Value::Object(sent)) => Value::Object(object(schema, &sent)),
            _ => args.clone(),
        },
        _ => args.clone(),
    }
}

fn object(schema: &Value, sent: &Map<String, Value>) -> Map<String, Value> {
    let required = |key: &str| {
        schema["required"]
            .as_array()
            .is_some_and(|names| names.iter().any(|name| name == key))
    };
    sent.iter()
        .filter(|(key, value)| required(key) || TEXT.contains(&key.as_str()) || !blank(value))
        .map(|(key, value)| (key.clone(), fit(&schema["properties"][key], value)))
        .collect()
}

fn blank(value: &Value) -> bool {
    value.is_null() || value.as_str().is_some_and(|text| text.trim().is_empty())
}

/// `value` as the type `schema` names, or as it is when it cannot be read as that.
fn fit(schema: &Value, value: &Value) -> Value {
    let kind = schema["type"].as_str().unwrap_or_default();
    let read = |text: &str| serde_json::from_str::<Value>(text.trim()).ok();
    match (kind, value) {
        ("integer" | "number", Value::String(text)) => read(text)
            .filter(Value::is_number)
            .unwrap_or_else(|| value.clone()),
        ("boolean", Value::String(text)) => match text.trim().to_ascii_lowercase().as_str() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            _ => value.clone(),
        },
        ("array", Value::Array(items)) => items
            .iter()
            .map(|item| fit(&schema["items"], item))
            .collect(),
        ("array", Value::String(text)) => match read(text) {
            Some(Value::Array(items)) => fit(schema, &Value::Array(items)),
            _ => json!([fit(&schema["items"], value)]),
        },
        ("array", Value::Object(_)) => json!([fit(&schema["items"], value)]),
        ("object", Value::Object(sent)) => Value::Object(object(schema, sent)),
        ("object", Value::String(text)) => match read(text) {
            Some(Value::Object(sent)) => Value::Object(object(schema, &sent)),
            _ => alone(schema, value),
        },
        _ => value.clone(),
    }
}

/// Text where an object is wanted is that object's one required argument, when it has just one and that is text:
/// `"report.pdf"` for `{"path": "report.pdf"}`.
fn alone(schema: &Value, value: &Value) -> Value {
    match schema["required"].as_array().map(Vec::as_slice) {
        Some([Value::String(key)]) if schema["properties"][key]["type"] == "string" => {
            json!({ key: value })
        }
        _ => value.clone(),
    }
}

/// The argument every tool takes besides its own: a few words on why the call is made, shown on its row. It is
/// optional, and a tool never reads it.
pub const WHY: &str = "why";

/// Adds the optional reason to a tool's parameters, unless the tool already has an argument of that name.
pub(crate) fn with_why(parameters: &mut Value) {
    if let Some(properties) = parameters
        .get_mut("properties")
        .and_then(Value::as_object_mut)
    {
        properties.entry(WHY).or_insert_with(
            || json!({ "type": "string", "description": "Why, in a few words; shown to the person." }),
        );
    }
}

/// The arguments without the reason, for the checks that compare them with what the tool declares.
pub(crate) fn without_why(args: &Value) -> Value {
    let mut args = args.clone();
    if let Some(object) = args.as_object_mut() {
        object.remove(WHY);
    }
    args
}

#[cfg(test)]
#[path = "tidy_tests.rs"]
mod tests;
