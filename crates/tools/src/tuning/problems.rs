//! What is wrong with the arguments of a call, in terms a tool's own schema gives: an argument the tool does not declare,
//! a required one that is missing, one of the wrong type. Read from structure, never from error text, so the same
//! mistake always has the same signature however the message is worded, and only mistakes that wording or argument
//! handling can fix are ever recorded.

use serde_json::{Value, json};

/// The kinds of mistake that a tool's description, a note on a parameter or an alias can fix.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// An argument the tool does not declare, such as `file` where the tool says `path`.
    UnknownParam,
    /// A required argument that was not sent.
    MissingArg,
    /// An argument of the wrong type, such as the text `"5"` where a number was wanted.
    WrongType,
}

impl Class {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::UnknownParam => "unknown_param",
            Self::MissingArg => "missing_arg",
            Self::WrongType => "wrong_type",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::UnknownParam, Self::MissingArg, Self::WrongType]
            .into_iter()
            .find(|class| class.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problem {
    pub class: Class,
    /// The argument it is about.
    pub param: String,
}

impl Problem {
    /// The problem as one string, the same for the same mistake in the same tool.
    #[must_use]
    pub fn signature(&self, tool: &str) -> String {
        format!("{tool}:{}:{}", self.class.name(), self.param)
    }
}

fn type_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn fits(kind: &str, value: &Value) -> bool {
    match kind {
        "integer" => {
            value.is_i64()
                || value.is_u64()
                || value
                    .as_f64()
                    .is_some_and(|f| f.is_finite() && f.fract() == 0.0)
        }
        other => type_of(value) == other,
    }
}

/// Everything wrong with `args` at the top level, in a fixed order. A schema with no `properties` has nothing to
/// compare with, and a property written as `null` is read as left out, as the validator does.
#[must_use]
pub fn problems(schema: &Value, args: &Value) -> Vec<Problem> {
    let (Some(properties), Some(sent)) = (
        schema.get("properties").and_then(Value::as_object),
        args.as_object(),
    ) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for key in sent.keys().filter(|key| !properties.contains_key(*key)) {
        found.push(Problem {
            class: Class::UnknownParam,
            param: key.clone(),
        });
    }
    for required in schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if sent.get(required).is_none() {
            found.push(Problem {
                class: Class::MissingArg,
                param: required.to_owned(),
            });
        }
    }
    for (key, value) in sent {
        let wanted = properties
            .get(key)
            .and_then(|property| property.get("type"))
            .and_then(Value::as_str);
        if let Some(kind) = wanted
            && !value.is_null()
            && !fits(kind, value)
        {
            found.push(Problem {
                class: Class::WrongType,
                param: key.clone(),
            });
        }
    }
    found.sort();
    found
}

/// The names and types of the arguments, never their values: this is all that is kept of a failed call, because the
/// values may be a person's files or words.
#[must_use]
pub fn shape(args: &Value) -> Value {
    let mut shape = serde_json::Map::new();
    if let Some(sent) = args.as_object() {
        for (key, value) in sent {
            shape.insert(key.clone(), json!(type_of(value)));
        }
    }
    Value::Object(shape)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> Value {
        json!({ "type": "object", "properties": { "path": { "type": "string" }, "limit": { "type": "integer" } }, "required": ["path"] })
    }

    #[test]
    fn a_guessed_name_is_an_unknown_argument_and_a_missing_one() {
        let found = problems(&schema(), &json!({ "file": "a.rs" }));
        assert_eq!(
            found
                .iter()
                .map(|p| p.signature("read"))
                .collect::<Vec<_>>(),
            ["read:unknown_param:file", "read:missing_arg:path"]
        );
    }

    #[test]
    fn a_number_written_as_text_is_the_wrong_type_and_null_is_left_out() {
        let found = problems(&schema(), &json!({ "path": "a", "limit": "5" }));
        assert_eq!(
            found,
            [Problem {
                class: Class::WrongType,
                param: "limit".into()
            }]
        );
        assert!(problems(&schema(), &json!({ "path": "a", "limit": null })).is_empty());
        assert!(problems(&schema(), &json!({ "path": "a", "limit": 5.0 })).is_empty());
    }

    #[test]
    fn the_shape_keeps_types_and_no_values() {
        assert_eq!(
            shape(&json!({ "path": "secret.txt", "n": 3 })),
            json!({ "path": "string", "n": "number" })
        );
    }
}
