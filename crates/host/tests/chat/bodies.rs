//! What a tool call sends to be shown under its row: its result in the shape that tool writes.

use serde_json::{Value, json};
use vivianne_host::chat::items::ToolItem;

fn body(
    name: &str,
    args: Value,
    output: Option<&str>,
    failed: bool,
    details: Option<Value>,
) -> Value {
    let item = ToolItem {
        id: "t".to_owned(),
        name: name.to_owned(),
        args,
        output: output.map(str::to_owned),
        is_error: failed,
        details,
    };
    serde_json::to_value(&item).unwrap()["body"].clone()
}

fn ran(name: &str, output: &str) -> Value {
    body(name, json!({}), Some(output), false, None)
}

#[test]
fn a_running_call_has_nothing_to_show_and_a_failed_one_shows_its_words_as_a_failure() {
    assert_eq!(body("read", json!({}), None, false, None), Value::Null);
    assert_eq!(
        body("read", json!({}), Some("     1\tx"), true, None),
        json!({"kind": "failed"})
    );
}

#[test]
fn each_tool_sends_the_shape_it_writes_and_anything_else_is_shown_as_it_came() {
    assert_eq!(
        ran("read", "     1\tfn main() {}\n\n[1 lines total]"),
        json!({"kind": "read", "value": {"rows": [[1, "fn main() {}"]], "notes": ["[1 lines total]"]}})
    );
    assert_eq!(
        ran("ls", "Listing . (depth=2):\n📁 src/\n  📄 lib.rs"),
        json!({"kind": "ls", "value": {"rows": [{"depth": 0, "name": "src", "is_dir": true}, {"depth": 1, "name": "lib.rs", "is_dir": false}], "notes": []}})
    );
    assert_eq!(
        ran("grep", "a.rs:3:let x"),
        json!({"kind": "grep", "value": {"files": [["a.rs", [[3, "let x"]]]], "notes": []}})
    );
    assert_eq!(
        ran("glob", "No files found"),
        json!({"kind": "glob", "value": {"paths": [], "note": null}})
    );
    assert_eq!(
        ran(
            "code_search",
            "1 results for: x\na.rs:1-2  (score 0.5)\n    let x"
        ),
        json!({"kind": "search", "value": {"header": "1 results for: x", "hits": [{"location": "a.rs:1-2", "score": "0.5", "preview": ["let x"]}], "notes": []}})
    );
    assert_eq!(ran("grep", "No matches found"), json!({"kind": "plain"}));
    assert_eq!(ran("shell", "done"), json!({"kind": "plain"}));
}

#[test]
fn a_clone_and_an_overview_send_rows_of_facts() {
    assert_eq!(
        ran("repo_clone", "Repository: a/b\nBranch: main"),
        json!({"kind": "facts", "value": {"facts": [["Branch", "main"]], "structure": []}})
    );
    let details = json!({"ecosystems": ["rust", "node"], "dependencyFiles": ["Cargo.toml"], "entrypoints": [], "packageManager": "cargo"});
    assert_eq!(
        body(
            "repo_overview",
            json!({}),
            Some("x\nTop-level structure:\nsrc/\nREADME.md"),
            false,
            Some(details)
        ),
        json!({"kind": "facts", "value": {
            "facts": [["Package manager", "cargo"], ["Ecosystems", "rust, node"], ["Dependencies", "Cargo.toml"]],
            "structure": ["src/", "README.md"],
        }})
    );
}

#[test]
fn diagnostics_say_which_lines_are_errors_and_an_edit_sends_what_went_and_came() {
    assert_eq!(
        ran("diagnostics", "No errors in a.rs\nmore"),
        json!({"kind": "clean", "value": "No errors in a.rs"})
    );
    assert_eq!(
        ran("diagnostics", "Couldn't check a.rs"),
        json!({"kind": "unchecked", "value": "Couldn't check a.rs"})
    );
    assert_eq!(
        ran("diagnostics", "a.rs:1 ERROR bad\nwarning: meh"),
        json!({"kind": "problems", "value": [{"text": "a.rs:1 ERROR bad", "error": true}, {"text": "warning: meh", "error": false}]})
    );
    assert_eq!(
        body(
            "edit",
            json!({"old_string": "a\nb", "new_string": "c"}),
            Some("ok"),
            false,
            None
        ),
        json!({"kind": "diff", "value": {"removed": ["a", "b"], "added": ["c"]}})
    );
}
