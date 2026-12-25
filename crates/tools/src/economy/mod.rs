//! Fewer turns and smaller results. See the README.
//!
//! An experiment: off unless the person turns it on (`economyTools`, `VIV_ECONOMY_TOOLS`). While it is off the tools
//! are exactly the conventional ones, in what the model is told of them and in what they do.

pub mod budget;
pub mod compact;
pub mod hydrate;
pub mod outline;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

/// Whether the experiment is on, shared by the toolbox and the tools it holds so that a change reaches them all.
#[derive(Debug, Clone, Default)]
pub struct Switch(Arc<AtomicBool>);

impl Switch {
    /// A switch that is already on (for a tool built by itself).
    #[must_use]
    pub fn on() -> Self {
        let switch = Self::default();
        switch.set(true);
        switch
    }

    #[must_use]
    pub fn is_on(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, on: bool) {
        self.0.store(on, Ordering::Relaxed);
    }
}

/// What `edit` said before its `verify` and its where-is-it errors.
const CLASSIC_EDIT: &str = "Replace text in a file. Each old_string must match the file's content EXACTLY, including indentation, and must appear exactly once (include enough surrounding lines to make it unique), unless replace_all is set. To make several changes in one file at once, pass edits: they apply in order, and if any one cannot be made none is. The result shows what was taken out and put in, and lists new errors a running language server finds in the file, and says when it checked and found none. If it says nothing about the file, nothing checked it: run the project's own build or test with shell, or call diagnostics.";

/// The arguments the experiment adds, by tool.
const ADDED: [(&str, &[&str]); 3] = [
    ("edit", &["verify", "verify_timeout_secs"]),
    ("read", &["paths", "outline", "symbol"]),
    ("shell", &["compact"]),
];

/// `definition` (a tool's name, description and parameters) as the model is shown it: with the experiment's additions
/// while it is on, and as it always was while it is off.
#[must_use]
pub fn gate(mut definition: Value, on: bool) -> Value {
    if on {
        return definition;
    }
    let name = definition["name"].as_str().unwrap_or_default().to_owned();
    let Some((_, added)) = ADDED.iter().find(|(tool, _)| *tool == name) else {
        return definition;
    };
    if let Some(properties) = definition["parameters"]["properties"].as_object_mut() {
        for key in *added {
            properties.remove(*key);
        }
    }
    match name.as_str() {
        "edit" => definition["description"] = Value::from(CLASSIC_EDIT),
        "read" => definition["parameters"]["required"] = serde_json::json!(["path"]),
        _ => {}
    }
    definition
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn off_removes_exactly_what_was_added_and_on_leaves_it() {
        let read = json!({"name": "read", "description": "d", "parameters": {"type": "object", "properties": {"path": {}, "paths": {}, "outline": {}, "symbol": {}, "offset": {}}, "required": []}});
        let off = gate(read.clone(), false);
        assert_eq!(off["parameters"]["required"], json!(["path"]));
        let keys: Vec<&String> = off["parameters"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .collect();
        assert_eq!(keys, ["offset", "path"]);
        assert_eq!(gate(read.clone(), true), read);
        let other = json!({"name": "grep", "parameters": {"properties": {"paths": {}}}});
        assert_eq!(gate(other.clone(), false), other);
    }

    #[test]
    fn the_real_definitions_gate_back_to_the_conventional_ones() {
        let all: Vec<Value> = crate::schemas::definitions()
            .into_iter()
            .chain(crate::simple::definitions())
            .collect();
        for name in ["edit", "read", "shell"] {
            let found = all.iter().find(|d| d["name"] == name).unwrap().clone();
            let text = gate(found.clone(), false).to_string();
            for (_, added) in ADDED {
                for key in added {
                    assert!(
                        !text.contains(&format!("\"{key}\":")),
                        "{name} still has {key}"
                    );
                }
            }
            assert!(gate(found, true).to_string().len() > text.len());
        }
    }
}
