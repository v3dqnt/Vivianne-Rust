//! What a tool call produced: its text, and the file change in it, in either version's shape.

use serde_json::Value;

/// The first file change of a tool call, as the chat's edit row draws it.
pub(super) struct Diff {
    pub path: String,
    pub old: String,
    pub new: String,
}

/// A tool call's content as text, and the first change in it.
pub(super) fn tool_content(content: Option<&Value>) -> (String, Option<Diff>) {
    let mut text = Vec::new();
    let mut diff = None;
    for block in content.and_then(Value::as_array).into_iter().flatten() {
        match block.get("type").and_then(Value::as_str) {
            Some("content") => {
                if let Some(t) = block.pointer("/content/text").and_then(Value::as_str) {
                    text.push(t.to_owned());
                }
            }
            Some("diff") => {
                let paths = changed_paths(block);
                text.extend(paths.iter().map(|path| format!("Edited {path}")));
                let path = paths.first().copied().unwrap_or_default().to_owned();
                let (old, new) = sides(block);
                diff.get_or_insert(Diff { path, old, new });
            }
            Some("terminal") => text.push("(terminal output)".to_owned()),
            _ => {}
        }
    }
    (text.join("\n"), diff)
}

/// v1 names one file on the block; v2 lists what changed.
fn changed_paths(block: &Value) -> Vec<&str> {
    let listed = block.get("changes").and_then(Value::as_array);
    listed
        .into_iter()
        .flatten()
        .chain(std::iter::once(block))
        .filter_map(|change| change.get("path").and_then(Value::as_str))
        .collect()
}

/// The text before and after: v1 sends both, v2 sends a patch in git's form.
fn sides(block: &Value) -> (String, String) {
    let Some(patch) = block.pointer("/patch/text").and_then(Value::as_str) else {
        let text = |key| {
            let value = block.get(key).and_then(Value::as_str);
            value.unwrap_or_default().to_owned()
        };
        return (text("oldText"), text("newText"));
    };
    let (mut old, mut new) = (Vec::new(), Vec::new());
    let mut in_hunk = false;
    for line in patch.lines() {
        if line.starts_with("@@") {
            in_hunk = true;
        } else if line.starts_with("diff --git ") {
            in_hunk = false;
        } else if in_hunk {
            if let Some(gone) = line.strip_prefix('-') {
                old.push(gone);
            } else if let Some(added) = line.strip_prefix('+') {
                new.push(added);
            } else if let Some(kept) = line.strip_prefix(' ') {
                old.push(kept);
                new.push(kept);
            }
        }
    }
    (old.join("\n"), new.join("\n"))
}
