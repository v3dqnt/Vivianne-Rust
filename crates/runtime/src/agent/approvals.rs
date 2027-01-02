use super::*;

/// What an approval card says: enough to decide on. A command that asks to leave the sandbox says so first and why; a
/// task that will run later unattended shows when and what it will be told; a write says how much it writes.
#[must_use]
#[allow(clippy::unnecessary_to_owned)]
pub fn approval_title(call: &ToolCall) -> String {
    let text = |k: &str| vivianne_core::guarded::seen(call.args[k].as_str().unwrap_or("").trim());
    let short = |t: &str, n: usize| {
        let mut cut: String = t.chars().take(n).collect();
        if t.chars().count() > n {
            cut.push('…');
        }
        cut.replace('\n', " ")
    };
    let escalation = text("sandbox_permissions");
    let mut title = if escalation.is_empty() {
        String::new()
    } else {
        let why = text("justification");
        format!(
            "Outside the sandbox ({escalation}){}: ",
            if why.is_empty() {
                String::new()
            } else {
                format!(", because {}", short(&why, 160))
            }
        )
    };
    let detail = match call.name.as_str() {
        "create_automation" | "schedule_create" | "update_automation" | "schedule_update" => {
            let when = [text("cron"), text("schedule"), text("when"), text("at")]
                .into_iter()
                .find(|t| !t.is_empty())
                .unwrap_or_default();
            let prompt = [text("prompt"), text("task"), text("message")]
                .into_iter()
                .find(|t| !t.is_empty())
                .unwrap_or_default();
            format!(
                "{} (runs later without asking){}{}",
                text("name"),
                if when.is_empty() {
                    String::new()
                } else {
                    format!(" at {when}")
                },
                if prompt.is_empty() {
                    String::new()
                } else {
                    format!(": {}", short(&prompt, 240))
                }
            )
        }
        // The check an edit runs afterwards is a command: the card says so, as it would for `shell`.
        "edit" if !text("verify").is_empty() => {
            format!(
                "{}, then runs: {}",
                text("path"),
                short(&text("verify"), 400)
            )
        }
        "write" => {
            let content = call.args["content"].as_str().unwrap_or("");
            format!(
                "{} ({} lines, {} bytes)",
                text("path"),
                content.lines().count(),
                content.len()
            )
        }
        _ => [
            "command",
            "path",
            "text",
            "signal",
            "sessionId",
            "job_id",
            "task_id",
        ]
        .iter()
        .find_map(|k| call.args[k].as_str())
        .map(|t| short(t, 400))
        .unwrap_or_default(),
    };
    title.push_str(&format!("{} {detail}", call.name).trim().to_owned());
    title
}

#[cfg(test)]
mod approval_title_tests {
    use super::*;

    fn call(name: &str, args: serde_json::Value) -> ToolCall {
        ToolCall {
            id: "1".into(),
            name: name.into(),
            args,
        }
    }

    #[test]
    fn an_approval_card_says_what_it_is_really_allowing() {
        let shell = approval_title(&call(
            "shell",
            serde_json::json!({ "command": "rm -rf build", "sandbox_permissions": "danger-full-access", "justification": "clean" }),
        ));
        assert!(
            shell.starts_with("Outside the sandbox (danger-full-access), because clean: "),
            "{shell}"
        );
        let later = approval_title(&call(
            "create_automation",
            serde_json::json!({ "name": "nightly", "cron": "0 3 * * *", "prompt": "push to main" }),
        ));
        assert!(
            later.contains("runs later without asking")
                && later.contains("0 3 * * *")
                && later.contains("push to main"),
            "{later}"
        );
        let write = approval_title(&call(
            "write",
            serde_json::json!({ "path": "a.rs", "content": "x\ny\n" }),
        ));
        assert_eq!(write, "write a.rs (2 lines, 4 bytes)");
        let edit = approval_title(&call(
            "edit",
            serde_json::json!({ "path": "a.rs", "old_string": "x", "new_string": "y", "verify": "cargo test" }),
        ));
        assert_eq!(edit, "edit a.rs, then runs: cargo test");
    }
}
