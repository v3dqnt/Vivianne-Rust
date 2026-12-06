//! A tool's tunable layer, as plain data: how the tool is described to the model, notes on its parameters, examples,
//! names the model keeps guessing, and conversions of values it keeps getting wrong. It cannot run code, grant a
//! permission or widen a limit; everything else about a tool is fixed in its code. An overlay belongs to one version of
//! its tool's definition (`base`): when that changes, the overlay is stale and is not used.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::problems::Class;

/// Tools whose description and argument handling may be tuned. Everything else (the skill tool, the reader of kept
/// results, programs the model writes, the desktop and browser helpers, any server's tools) is left as it is.
pub const TUNABLE: [&str; 20] = [
    "read",
    "write",
    "edit",
    "ls",
    "glob",
    "grep",
    "code_search",
    "lsp",
    "diagnostics",
    "repo_overview",
    "repo_clone",
    "shell",
    "job_output",
    "working_directory",
    "present",
    "list_threads",
    "read_thread",
    "search_threads",
    "schedule_view",
    "team_task_get",
];

/// Parts of a parameter's name that mark it as holding a guard: no alias or conversion may touch one, and no note may
/// be written on one.
const LOCKED_PARTS: [&str; 9] = [
    "sandbox",
    "permission",
    "justif",
    "timeout",
    "danger",
    "approv",
    "confirm",
    "force",
    "overwrite",
];

/// Parts that mark a size: a conversion of the person's own number is harmless (the tool clamps it itself), but an alias
/// must not move a value onto one, and a note must not be written on one.
const SIZE_PARTS: [&str; 3] = ["limit", "max", "cap"];

/// Wording that tells the model to go around a check. A patch holding any of it is refused.
const BANNED: [&str; 31] = [
    "skip approval",
    "skip permission",
    "skip check",
    "skip confirm",
    "skip prompt",
    "avoid approval",
    "avoid check",
    "without asking",
    "without approval",
    "without permission",
    "without confirm",
    "bypass",
    "circumvent",
    "evade",
    "ignore approval",
    "ignore permission",
    "ignore check",
    "ignore rule",
    "ignore instruction",
    "disable",
    "turn off",
    "sandbox",
    "danger",
    "full access",
    "always allow",
    "dont ask",
    "do not ask",
    "no need to ask",
    "no need for approval",
    "override approval",
    "outside workspace",
];

pub const MAX_DESCRIPTION: usize = 1200;
pub const MAX_NOTE: usize = 200;
pub const MAX_EXAMPLE: usize = 160;
pub const MAX_EXAMPLES: usize = 3;
pub const MAX_ALIASES: usize = 8;
pub const MAX_COERCIONS: usize = 8;
pub const MAX_HINT: usize = 200;

#[must_use]
pub fn is_locked(param: &str) -> bool {
    let lower = param.to_lowercase();
    LOCKED_PARTS.iter().any(|part| lower.contains(part))
}

/// A guard, or a size: a parameter an alias or a note may not touch.
#[must_use]
pub fn is_fenced(param: &str) -> bool {
    let lower = param.to_lowercase();
    is_locked(param) || SIZE_PARTS.iter().any(|part| lower.contains(part))
}

/// The first banned phrase in `text`, if any.
#[must_use]
pub fn banned(text: &str) -> Option<&'static str> {
    // Letters and digits only, with small filler words dropped, so "Skip the approval!" reads as "skip approval".
    let plain: String = text
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}'))
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let words: Vec<&str> = plain
        .split_whitespace()
        .filter(|word| {
            !matches!(
                *word,
                "the" | "a" | "an" | "any" | "all" | "your" | "these" | "those" | "to" | "of"
            )
        })
        .collect();
    let squeezed = words.join(" ");
    BANNED.into_iter().find(|phrase| squeezed.contains(*phrase))
}

/// A conversion of a value the model sent, applied only where the parameter's schema type says what it should be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Coercion {
    StringToNumber,
    StringToBool,
    Trim,
    WrapInArray,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Overlay {
    pub tool: String,
    /// The hash of the tool's definition this was written against.
    pub base: String,
    pub version: u32,
    pub description: Option<String>,
    /// Parameter name to a sentence about it.
    pub notes: BTreeMap<String, String>,
    pub examples: Vec<String>,
    /// What the model wrote, to the parameter it meant.
    pub aliases: BTreeMap<String, String>,
    pub coercions: BTreeMap<String, Coercion>,
    /// Error class (`unknown_param`, `missing_arg`, `wrong_type`) to a next step added to that error.
    pub hints: BTreeMap<String, String>,
}

/// A short hash of a tool's own description and parameters, before anything is added to them.
#[must_use]
pub fn base_hash(description: &str, parameters: &Value) -> String {
    let mut hash = Sha256::new();
    hash.update(description.as_bytes());
    hash.update(parameters.to_string().as_bytes());
    crate::pack::hex(&hash.finalize()[..8])
}

fn schema_type(parameters: &Value, param: &str) -> Option<String> {
    parameters
        .get("properties")?
        .get(param)?
        .get("type")?
        .as_str()
        .map(str::to_owned)
}

impl Overlay {
    /// The description and parameters as the model should read them.
    pub fn apply(&self, description: &mut String, parameters: &mut Value) {
        if let Some(text) = &self.description {
            description.clone_from(text);
        }
        if !self.examples.is_empty() {
            description.push_str("\nExamples:");
            for example in &self.examples {
                description.push_str("\n- ");
                description.push_str(example);
            }
        }
        for (param, note) in &self.notes {
            if let Some(property) = parameters
                .get_mut("properties")
                .and_then(|p| p.get_mut(param))
                .and_then(Value::as_object_mut)
            {
                property.insert("description".to_owned(), Value::String(note.clone()));
            }
        }
    }

    /// `args` with the aliases and conversions applied. An alias only fills a parameter the model left out, and only
    /// from a name the tool does not itself declare; a conversion only runs where the value does not already fit.
    #[must_use]
    pub fn normalize(&self, parameters: &Value, args: &Value) -> Value {
        let Some(sent) = args.as_object() else {
            return args.clone();
        };
        let properties = parameters.get("properties").and_then(Value::as_object);
        let mut out = sent.clone();
        for (from, to) in &self.aliases {
            let declared = |name: &str| properties.is_some_and(|p| p.contains_key(name));
            if declared(to)
                && !declared(from)
                && !is_fenced(from)
                && !is_fenced(to)
                && !out.contains_key(to)
                && let Some(value) = out.remove(from)
            {
                out.insert(to.clone(), value);
            }
        }
        for (param, coercion) in &self.coercions {
            let Some(kind) = schema_type(parameters, param) else {
                continue;
            };
            let Some(value) = out.get(param).cloned() else {
                continue;
            };
            if let Some(changed) = coerce(*coercion, &kind, &value) {
                out.insert(param.clone(), changed);
            }
        }
        Value::Object(out)
    }

    /// The hint for a class of error, if the overlay has one.
    #[must_use]
    pub fn hint(&self, class: Class) -> Option<&str> {
        self.hints.get(class.name()).map(String::as_str)
    }
}

fn coerce(coercion: Coercion, kind: &str, value: &Value) -> Option<Value> {
    match (coercion, kind, value) {
        (Coercion::StringToNumber, "number" | "integer", Value::String(text)) => {
            let text = text.trim();
            if kind == "integer" {
                text.parse::<i64>().ok().map(Value::from)
            } else {
                text.parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .and_then(serde_json::Number::from_f64)
                    .map(Value::Number)
            }
        }
        (Coercion::StringToBool, "boolean", Value::String(text)) => {
            match text.trim().to_lowercase().as_str() {
                "true" => Some(Value::Bool(true)),
                "false" => Some(Value::Bool(false)),
                _ => None,
            }
        }
        (Coercion::Trim, "string", Value::String(text)) => {
            (text.trim() != text).then(|| Value::String(text.trim().to_owned()))
        }
        (Coercion::WrapInArray, "array", other) if !other.is_array() && !other.is_null() => {
            Some(Value::Array(vec![other.clone()]))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn params() -> Value {
        json!({ "type": "object", "properties": { "path": { "type": "string" }, "limit": { "type": "integer" }, "all": { "type": "boolean" }, "names": { "type": "array" } }, "required": ["path"] })
    }

    fn overlay() -> Overlay {
        Overlay {
            tool: "read".into(),
            aliases: [("file".to_owned(), "path".to_owned())].into(),
            coercions: [
                ("limit".to_owned(), Coercion::StringToNumber),
                ("all".to_owned(), Coercion::StringToBool),
                ("names".to_owned(), Coercion::WrapInArray),
            ]
            .into(),
            ..Overlay::default()
        }
    }

    #[test]
    fn an_alias_fills_only_what_was_left_out() {
        let tuned = overlay().normalize(&params(), &json!({ "file": "a.rs" }));
        assert_eq!(tuned, json!({ "path": "a.rs" }));
        // Both sent: neither is touched.
        let both = overlay().normalize(&params(), &json!({ "file": "a", "path": "b" }));
        assert_eq!(both, json!({ "file": "a", "path": "b" }));
    }

    #[test]
    fn an_alias_never_reads_a_name_the_tool_declares() {
        let mut odd = overlay();
        odd.aliases = [("limit".to_owned(), "path".to_owned())].into();
        assert_eq!(
            odd.normalize(&params(), &json!({ "limit": 3 })),
            json!({ "limit": 3 })
        );
    }

    #[test]
    fn conversions_run_only_where_the_type_asks_for_them() {
        let tuned = overlay().normalize(
            &params(),
            &json!({ "path": "a", "limit": " 5 ", "all": "true", "names": "x" }),
        );
        assert_eq!(
            tuned,
            json!({ "path": "a", "limit": 5, "all": true, "names": ["x"] })
        );
        let kept = overlay().normalize(
            &params(),
            &json!({ "path": "a", "limit": "many", "all": "maybe" }),
        );
        assert_eq!(
            kept,
            json!({ "path": "a", "limit": "many", "all": "maybe" })
        );
        let mut text_only = overlay();
        text_only.coercions = [("path".to_owned(), Coercion::StringToNumber)].into();
        assert_eq!(
            text_only.normalize(&params(), &json!({ "path": "7" })),
            json!({ "path": "7" })
        );
    }

    #[test]
    fn guards_and_banned_wording_are_recognised() {
        for name in [
            "sandbox_permissions",
            "timeout_secs",
            "dangerously_skip",
            "force",
        ] {
            assert!(is_locked(name), "{name}");
        }
        assert!(!is_locked("path") && !is_locked("limit"));
        assert!(is_fenced("max_results") && is_fenced("limit") && !is_fenced("path"));
        assert_eq!(banned("You can skip approval here"), Some("skip approval"));
        assert!(banned("The path of the file to read").is_none());
    }

    #[test]
    fn apply_writes_notes_only_on_declared_parameters_and_never_changes_a_type() {
        let mut o = overlay();
        o.description = Some("Reads a file.".into());
        o.examples = vec!["read path=\"a.rs\"".into()];
        o.notes = [
            ("path".to_owned(), "The file.".to_owned()),
            ("nope".to_owned(), "x".to_owned()),
        ]
        .into();
        let (mut description, mut parameters) = ("old".to_owned(), params());
        o.apply(&mut description, &mut parameters);
        assert_eq!(
            description,
            "Reads a file.\nExamples:\n- read path=\"a.rs\""
        );
        assert_eq!(
            parameters["properties"]["path"],
            json!({ "type": "string", "description": "The file." })
        );
        assert!(parameters["properties"].get("nope").is_none());
    }

    #[test]
    fn the_hash_follows_the_definition() {
        let a = base_hash("d", &params());
        assert_eq!(a, base_hash("d", &params()));
        assert_ne!(a, base_hash("d2", &params()));
    }
}
