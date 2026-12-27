//! Work handed over that belongs to no project. It runs by itself in a folder of its own, so what is left to ask about
//! is what reaches past that: speaking to people, what cannot be undone, and starting work somewhere else.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use crate::delegated::asks_every_time;

/// Tools that start or change work outside the folder: another thread, a task that runs later, a program under a
/// debugger (which nothing holds to the folder), or forgetting what the person knows.
const ELSEWHERE: [&str; 13] = [
    "spawn_thread",
    "message_thread",
    "ask_thread",
    "schedule_create",
    "schedule_edit",
    "create_automation",
    "delete_automation",
    "set_automation_enabled",
    "open_hive",
    "debug",
    "debug_run",
    "lsp_edit",
    "forget",
];
/// Where keys and sign-ins are kept. A call that names one is asked about; a command can still get there unseen.
const PRIVATE: [&str; 7] = [
    ".ssh",
    ".viv",
    ".aws",
    ".gnupg",
    ".claude",
    ".codex",
    "auth.json",
];

/// Whether the call is one to ask about although nothing else is. `root` is the job's own folder.
#[must_use]
pub fn reaches_out(name: &str, args: &Value, root: &Path) -> bool {
    ELSEWHERE.contains(&name) || asks_every_time(name, args) || names_private(args, root)
}

fn names_private(args: &Value, root: &Path) -> bool {
    // The job's own folder is under one of them.
    let own = root.display().to_string().replace('\\', "/").to_lowercase();
    [
        "path",
        "file_path",
        "command",
        "cwd",
        "pattern",
        "code",
        "text",
    ]
    .iter()
    .filter_map(|key| args[*key].as_str())
    .any(|value| {
        let value = value.replace('\\', "/").to_lowercase().replace(&own, ".");
        PRIVATE.iter().any(|name| value.contains(name))
    })
}

/// `path` with the links in it followed, as far as it exists.
fn real(path: &Path) -> PathBuf {
    for near in path.ancestors() {
        if let Ok(found) = near.canonicalize() {
            return match path.strip_prefix(near) {
                Ok(rest) if !rest.as_os_str().is_empty() => found.join(rest),
                _ => found,
            };
        }
    }
    path.to_path_buf()
}

/// Whether the call names files and every one of them is inside `root`. Relative ones start at `root`.
#[must_use]
pub fn inside(args: &Value, root: &Path) -> bool {
    let named: Vec<&str> = ["path", "file_path", "file", "files", "paths"]
        .iter()
        .flat_map(|key| match &args[*key] {
            Value::Array(all) => all.iter().collect(),
            one => vec![one],
        })
        .filter_map(|v| v.as_str().or_else(|| v["path"].as_str()))
        .collect();
    !named.is_empty()
        && named.iter().all(|value| {
            let path = Path::new(value);
            !value.starts_with('~')
                && !path.components().any(|c| c == Component::ParentDir)
                && real(&root.join(path)).starts_with(real(root))
        })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_reaches_past_the_folder_is_asked_about_and_the_rest_runs() {
        let root = std::env::temp_dir().join(".viv").join("job");
        let out = |name: &str, args: Value| reaches_out(name, &args, &root);
        for (name, args) in [
            ("shell", json!({ "command": "python make.py" })),
            ("write", json!({ "path": root.join("a.txt") })),
            ("read", json!({ "path": "/home/x/notes.txt" })),
            ("task", json!({})),
            ("recall", json!({})),
            ("web_fetch", json!({ "url": "https://x" })),
            ("mcp__computer__desktop_snapshot", json!({})),
        ] {
            assert!(!out(name, args.clone()), "{name} {args}");
        }
        for (name, args) in [
            ("shell", json!({ "command": "git push" })),
            ("shell", json!({ "command": "cat ~/.ssh/id_ed25519" })),
            ("read", json!({ "path": "C:\\Users\\x\\.viv\\auth.json" })),
            ("mcp__gmail__send", json!({})),
            ("spawn_thread", json!({})),
            ("forget", json!({})),
        ] {
            assert!(out(name, args.clone()), "{name} {args}");
        }
    }

    #[test]
    fn a_file_is_inside_only_when_it_says_so_plainly() {
        let root = std::env::temp_dir();
        assert!(inside(&json!({ "path": "a/b.txt" }), &root));
        for no in [
            json!({ "path": "../a" }),
            json!({ "path": "/etc/passwd" }),
            json!({ "files": [{ "path": "a" }, { "path": "~/b" }] }),
            json!({ "command": "ls" }),
        ] {
            assert!(!inside(&no, &root), "{no}");
        }
    }
}
