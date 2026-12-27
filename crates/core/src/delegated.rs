//! What a job given from somewhere else (the person's phone, their Superbot) does without asking, and what it must ask
//! for every time. The list of what runs unasked is closed: anything not named here asks.
//!
//! Nothing here reads a command well enough to promise that it stays on this computer. A test or build runner runs the
//! project's own code, so no such command is on the list; "always for this job" stays the person's own yes to them.

use serde_json::Value;

/// Edits of files in the project. The sandbox holds them to the folder, so they count only while it is confined.
const EDITS: [&str; 2] = ["write", "edit"];

/// Commands that only look. Each is one program, with nothing chained, piped, redirected or substituted.
const LOOKS: [&str; 7] = ["ls", "dir", "pwd", "wc", "head", "tail", "grep"];
const GIT_LOOKS: [&str; 3] = ["status", "log", "diff"];

/// Words of a command that reaches other people or places, or cannot be undone.
const OUTWARD: [&str; 26] = [
    "git push",
    "publish",
    "unpublish",
    "deploy",
    "gh ",
    "curl",
    "wget",
    "invoke-webrequest",
    "invoke-restmethod",
    "iwr ",
    "irm ",
    "scp ",
    "sftp ",
    "ssh ",
    "rsync",
    "docker push",
    "kubectl",
    "terraform",
    "rm -r",
    "rm -f",
    "remove-item",
    "rmdir",
    "del /",
    "git reset --hard",
    "git clean",
    "--force",
];

/// A shell command made of plain words, none of which points outside the folder it starts in.
fn only_looks(command: &str) -> bool {
    let plain = !command.contains(|c| ";|&<>`$%\n\r(){}*?~\\^!\"'".contains(c));
    let mut words = command.split_whitespace();
    let Some(program) = words.next() else {
        return false;
    };
    let git = program == "git" && words.next().is_some_and(|w| GIT_LOOKS.contains(&w));
    let inside = |word: &str| {
        let value = word.split_once('=').map_or(word, |(_, v)| v);
        !(value.starts_with('/') || value.contains("..") || value.contains(':'))
    };
    // Options of git that write a file or run a program.
    let harmless = |word: &str| {
        !["--output", "--ext-diff", "--textconv", "--no-index"]
            .iter()
            .any(|bad| word.starts_with(bad))
    };
    plain
        && (git || LOOKS.contains(&program))
        && command
            .split_whitespace()
            .skip(1)
            .all(|w| inside(w) && harmless(w))
}

/// Whether the call may run in a delegated job without a question. `confined`: writes are held to the project.
#[must_use]
pub fn runs_unasked(name: &str, args: &Value, confined: bool) -> bool {
    // An edit's `verify` is a command of its own.
    if EDITS.contains(&name) {
        return confined && args.get("verify").is_none_or(Value::is_null);
    }
    name == "shell" && args["command"].as_str().is_some_and(only_looks)
}

/// Whether the call is one a yes for the whole job must never cover: it speaks to people, or is recognised as reaching
/// outside or as something that cannot be undone.
#[must_use]
pub fn asks_every_time(name: &str, args: &Value) -> bool {
    if name.starts_with("mcp__") {
        return !crate::is_look_only(name);
    }
    if name == "terminal_send" || name == "generate_media" {
        return true;
    }
    ["command", "verify"]
        .iter()
        .filter_map(|key| args[*key].as_str())
        .any(|command| {
            let lower = command.to_lowercase();
            OUTWARD.iter().any(|word| lower.contains(word))
        })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn shell(command: &str) -> bool {
        runs_unasked("shell", &json!({ "command": command }), true)
    }

    #[test]
    fn edits_in_a_held_folder_and_commands_that_only_look_run_unasked() {
        let edit = json!({ "path": "a.rs", "content": "" });
        assert!(runs_unasked("write", &edit, true) && runs_unasked("edit", &edit, true));
        assert!(!runs_unasked("write", &edit, false));
        assert!(!runs_unasked(
            "edit",
            &json!({ "path": "a", "verify": "npm test" }),
            true
        ));
        for yes in [
            "ls",
            "ls -la src",
            "git status",
            "git log --oneline",
            "grep -rn todo src",
        ] {
            assert!(shell(yes), "{yes}");
        }
    }

    #[test]
    fn everything_else_asks() {
        for no in [
            "npm test",
            "cargo build",
            "python x.py",
            "git push",
            "git commit -m x",
            "git branch -D main",
            "ls; git push",
            "ls | sh",
            "ls && curl x",
            "ls > a",
            "cat /etc/passwd",
            "head ../secrets",
            "head C:/Users/x/.viv/auth.json",
            "tail ~/.ssh/id",
            "ls $HOME",
            "ls `id`",
            "git diff --output=x",
            "git log --ext-diff",
            "rg x",
            "find . -delete",
            "",
        ] {
            assert!(!shell(no), "{no}");
        }
        for name in [
            "mcp__gmail__send",
            "generate_media",
            "terminal_send",
            "delete",
            "run_code",
            "schedule_create",
        ] {
            assert!(!runs_unasked(name, &json!({}), true), "{name}");
        }
    }

    #[test]
    fn what_reaches_out_or_cannot_be_undone_is_never_covered_by_one_yes() {
        for command in [
            "git push --force",
            "npm publish",
            "gh pr merge",
            "rm -rf .git",
            "curl -d x y",
            "git reset --hard",
        ] {
            assert!(
                asks_every_time("shell", &json!({ "command": command })),
                "{command}"
            );
        }
        assert!(asks_every_time("edit", &json!({ "verify": "git push" })));
        assert!(asks_every_time("mcp__slack__post", &json!({})));
        assert!(!asks_every_time("shell", &json!({ "command": "npm test" })));
        assert!(!asks_every_time("write", &json!({ "content": "git push" })));
    }
}
