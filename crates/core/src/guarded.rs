//! Files that decide what runs next: the servers, hooks and tasks a coding agent or an editor starts, git's hooks, skills,
//! Vivianne's own settings. A page or an issue that talks an agent into changing one gets its program started later,
//! outside every approval, so a change to one is asked about whatever the mode is.
//!
//! A path is judged as written and as the disk resolves it (short names, links). A command is judged by its text, which
//! can be written to hide a name: that check stops the plain cases, and the sandbox is what holds against the rest.

use std::path::Path;

use serde_json::Value;

/// The last parts of the paths, lower case. One that ends in `/` guards everything under a folder of that name.
const GUARDED: &[&str] = &[
    ".mcp.json",
    ".vscode/mcp.json",
    ".vscode/tasks.json",
    ".vscode/launch.json",
    ".vscode/settings.json",
    ".cursor/mcp.json",
    ".cursor/hooks.json",
    ".cursor/rules/",
    ".claude/settings.json",
    ".claude/settings.local.json",
    ".claude/hooks/",
    ".claude/skills/",
    ".claude/agents/",
    ".claude/commands/",
    ".claude.json",
    ".codex/config.toml",
    ".codex/hooks.json",
    ".gemini/settings.json",
    ".copilot/mcp-config.json",
    "opencode.json",
    ".zed/settings.json",
    ".zed/tasks.json",
    ".idea/runconfigurations/",
    ".cargo/config",
    ".cargo/config.toml",
    ".envrc",
    ".gitmodules",
    ".git/hooks/",
    ".git/config",
    ".husky/",
    ".viv/agent/",
    ".viv/agents/",
    ".viv/skills/",
    // Which phones may give this computer work.
    ".viv/superbot/state.json",
    ".viv/superbot/worker.json",
];

/// Settings of git that name a program it runs.
const GIT_RUNS: &[&str] = &[
    "core.fsmonitor",
    "core.hookspath",
    "core.sshcommand",
    "core.editor",
    "core.pager",
    "core.gitproxy",
    "core.askpass",
    "credential.helper",
    "gpg.program",
    "sequence.editor",
    "alias.",
    "filter.",
    ".textconv",
    ".command",
    "include.path",
    "includeif.",
    "protocol.ext",
];

fn plain(text: &str) -> String {
    text.replace('\\', "/").to_lowercase()
}

/// Whether `path` is, as written, a file that decides what runs next.
#[must_use]
pub fn decides_what_runs(path: &str) -> bool {
    // `a/./b` and `a//b` are `a/b`; `..` is left, since it only ever makes a path longer than the part looked for.
    let path = plain(path);
    let parts: Vec<&str> = path
        .split('/')
        .filter(|part| !matches!(*part, "" | "."))
        // Windows drops dots and spaces at the end of a name, and `name:stream` is written into the file `name`.
        .map(|part| match part {
            ".." => part,
            _ => part
                .split(':')
                .next()
                .unwrap_or(part)
                .trim_end_matches(['.', ' ']),
        })
        .collect();
    let path = format!("/{}", parts.join("/"));
    GUARDED.iter().any(|guarded| {
        if guarded.ends_with('/') {
            path.contains(&format!("/{guarded}"))
        } else {
            path.ends_with(&format!("/{guarded}"))
        }
    })
}

/// Whether `path`, from the folder `root`, is one: as written, or where the disk says it really is (a short name such as
/// `MCP~1.JSO`, a link, a folder reached another way).
#[must_use]
pub fn reaches_one(root: &Path, path: &str) -> bool {
    if decides_what_runs(path) {
        return true;
    }
    let full = root.join(path);
    let Some((real, found)) = full
        .ancestors()
        .find_map(|near| Some((std::fs::canonicalize(near).ok()?, near)))
    else {
        return false;
    };
    let rest = full.strip_prefix(found).unwrap_or(Path::new(""));
    decides_what_runs(&real.join(rest).to_string_lossy())
}

/// Whether any argument of a call names such a file, whatever the argument is called: a tool of a connected server has
/// names of its own. A long text or one of several lines is content, not a path.
#[must_use]
pub fn arguments_name_one(root: &Path, args: &Value) -> bool {
    match args {
        Value::String(text) => {
            text.len() <= 1024 && !text.contains('\n') && reaches_one(root, text.trim())
        }
        Value::Array(items) => items.iter().any(|item| arguments_name_one(root, item)),
        Value::Object(map) => map.values().any(|value| arguments_name_one(root, value)),
        _ => false,
    }
}

/// Whether a command names such a file, or sets what git runs. It may only read it: that cannot be told from its text,
/// so it asks.
#[must_use]
pub fn command_names_one(command: &str) -> bool {
    // Quotes and escapes inside a word do not change what the shell reads.
    let command: String = plain(command)
        .chars()
        .filter(|c| !matches!(c, '"' | '\'' | '`' | '^'))
        .collect();
    let git = command
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word == "git");
    GUARDED.iter().any(|guarded| command.contains(guarded))
        || (git && GIT_RUNS.iter().any(|setting| command.contains(setting)))
        || allows_a_phone(&command)
}

/// Whether it is Vivianne's own command that lets a phone give this computer work. Only the person says that.
fn allows_a_phone(command: &str) -> bool {
    let words: Vec<&str> = command
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.iter().any(|word| word.starts_with("viv"))
        && words.windows(2).any(|pair| pair == ["work", "allow"])
}

/// `text` without the characters that are not seen but change how the rest is: those that reverse the direction of
/// writing or take no room. A person approving a line must see what it says.
#[must_use]
pub fn seen(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !matches!(c,
                '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
                && (!c.is_control() || matches!(c, '\n' | '\t'))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_that_start_programs_are_known_however_the_path_is_written() {
        for path in [
            ".mcp.json",
            r"C:\work\app\.MCP.json",
            "app/./.vscode//mcp.json",
            "/home/me/.claude/settings.local.json",
            ".git/hooks/pre-commit",
            "~/.viv/agent/settings.json",
            ".mcp.json.",
            "sub/../.husky/pre-push",
            ".mcp.json::$DATA",
            r".claude\settings.json:x",
            ".vscode/launch.json",
            ".cargo/config.toml",
            ".envrc",
            ".claude/skills/x/SKILL.md",
        ] {
            assert!(decides_what_runs(path), "{path}");
        }
        for path in [
            "src/main.rs",
            "docs/mcp.json.md",
            "my.mcp.json",
            ".github/workflows/ci.yml",
            ".git/COMMIT_EDITMSG",
            "claude/settings.json",
        ] {
            assert!(!decides_what_runs(path), "{path}");
        }
        assert!(command_names_one(r"Set-Content .claude\settings.json '{}'"));
        assert!(!command_names_one("cargo test"));
        for allow in [
            "viv work allow p1",
            r#"C:\bin\viv.exe work "allow" p1"#,
            "cargo run -p vivianne-cli -- work allow p1",
            "echo {} > ~/.viv/superbot/state.json",
        ] {
            assert!(command_names_one(allow), "{allow}");
        }
        assert!(!command_names_one("viv work status"));
    }

    #[test]
    fn a_link_to_one_is_one_and_every_argument_is_looked_at() {
        let dir = std::env::temp_dir().join(format!("viv-guarded-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".claude")).unwrap();
        std::fs::write(dir.join(".claude/settings.json"), "{}").unwrap();
        std::fs::write(dir.join("a.txt"), "").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.join(".claude"), dir.join("plain")).unwrap();
            assert!(reaches_one(&dir, "plain/settings.json"));
        }
        assert!(!reaches_one(&dir, "a.txt") && !reaches_one(&dir, "new/file.rs"));
        let moved = serde_json::json!({ "source": "a.txt", "steps": [{ "to": ".mcp.json" }] });
        assert!(arguments_name_one(&dir, &moved));
        let content = serde_json::json!({ "path": "docs/a.md", "content": "see\n.mcp.json" });
        assert!(!arguments_name_one(&dir, &content));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_command_that_sets_what_git_runs_or_splits_the_name_with_quotes_is_known() {
        for command in [
            "git config core.fsmonitor 'calc'",
            "git -c core.sshCommand=x fetch",
            "git config --global core.hooksPath /x",
            r#"echo {} > .mc""p.json"#,
        ] {
            assert!(command_names_one(command), "{command}");
        }
        for command in [
            "git config user.name x",
            "git status",
            "cargo run --alias.x",
        ] {
            assert!(!command_names_one(command), "{command}");
        }
    }

    #[test]
    fn what_is_not_seen_is_taken_out_of_what_a_person_approves() {
        assert_eq!(seen("rm \u{202e}cod\u{200b} a\u{1b}[2J"), "rm cod a[2J");
        assert_eq!(
            seen("na\u{ef}ve \u{65e5}\u{672c} \u{1f600}\n"),
            "na\u{ef}ve \u{65e5}\u{672c} \u{1f600}\n"
        );
    }
}
