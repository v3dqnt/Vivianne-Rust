//! A job held to a folder of its own: work handed over that belongs to no project. What it reads may be anyone's words,
//! so it asks before it looks or writes anywhere else, and before every tool that could.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

/// Tools that need no question while every path they are given is inside the folder.
const INSIDE: [&str; 9] = [
    "read",
    "ls",
    "grep",
    "glob",
    "write",
    "edit",
    "present",
    "code_search",
    "repo_overview",
];
/// And those that name no place. A command is judged as any delegated one, which refuses paths that lead out.
const NOWHERE: [&str; 9] = [
    "ask",
    "more_tools",
    "shell",
    "job_output",
    "job_list",
    "terminal_read",
    "terminal_list",
    "read_tool_result",
    "present_plan",
];
/// The arguments that name a place.
const PLACES: [&str; 7] = ["path", "file_path", "file", "files", "paths", "dir", "cwd"];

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

fn leaves(value: &str, root: &Path, cwd: &Path) -> bool {
    let path = Path::new(value);
    value.starts_with('~')
        || value.contains("://")
        || path.components().any(|c| c == Component::ParentDir)
        || !real(&cwd.join(path)).starts_with(real(root))
}

/// Whether the call reaches, or could reach, outside `root`. `cwd` is where its relative paths start.
#[must_use]
pub fn strays(name: &str, args: &Value, root: &Path, cwd: &Path) -> bool {
    if NOWHERE.contains(&name) {
        return false;
    }
    if !INSIDE.contains(&name) {
        return true;
    }
    // A glob's pattern is a path too; grep's is what to look for.
    let keys = PLACES
        .iter()
        .copied()
        .chain((name == "glob").then_some("pattern"));
    keys.flat_map(|key| match &args[key] {
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    })
    .filter_map(|v| v.as_str().or_else(|| v["path"].as_str()))
    .any(|value| leaves(value, root, cwd))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_what_stays_in_the_folder_goes_without_a_question() {
        let root = std::env::temp_dir();
        let check = |name: &str, args: Value| strays(name, &args, &root, &root);
        assert!(!check("read", json!({ "path": "a.txt" })));
        assert!(!check("write", json!({ "path": root.join("b/c.txt") })));
        assert!(!check("ls", json!({})));
        assert!(!check("grep", json!({ "pattern": "a..b" })));
        assert!(
            !check("shell", json!({ "command": "npm test" })),
            "its own rules"
        );
        for (name, args) in [
            ("read", json!({ "path": "../secrets" })),
            ("read", json!({ "path": "~/.ssh/id" })),
            ("read", json!({ "path": "/etc/passwd" })),
            (
                "write",
                json!({ "file_path": root.parent().unwrap().join("x") }),
            ),
            ("glob", json!({ "pattern": "../**" })),
            ("present", json!({ "files": [{ "path": "../x" }] })),
            ("task", json!({})),
            ("run_code", json!({})),
            ("read_thread", json!({ "id": "t" })),
            ("recall", json!({})),
            ("web_fetch", json!({ "url": "https://x" })),
        ] {
            assert!(check(name, args), "{name}");
        }
    }
}
