//! Which conversation opened a pull request, and whether another model is another model.

use vivianne_core::{Message, Role, ToolCall};

/// A pull request: `owner/name` and its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRef {
    pub repo: String,
    pub number: u64,
}

/// Whether `command` creates a pull request. A command that only reads or mentions one does not.
fn creates(command: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    let gh_create = words
        .windows(3)
        .any(|w| w[0].trim_end_matches(".exe").ends_with("gh") && w[1] == "pr" && w[2] == "create");
    let api_post = command.contains("gh api")
        && command.contains("/pulls")
        && (command.contains("-f title") || command.contains("-F title"));
    gh_create || api_post
}

/// The first pull request address in `text`.
fn address(text: &str) -> Option<PullRef> {
    let mut rest = text;
    while let Some(at) = rest.find("github.com/") {
        rest = &rest[at + "github.com/".len()..];
        let mut parts = rest.split('/');
        let (Some(owner), Some(name), Some("pull"), Some(tail)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
        let plain = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        };
        if let Ok(number) = digits.parse()
            && plain(owner)
            && plain(name)
        {
            return Some(PullRef {
                repo: format!("{owner}/{name}"),
                number,
            });
        }
    }
    None
}

/// The pull request a shell call opened: the call creates one and its result gives the address.
#[must_use]
pub fn created_by(call: &ToolCall, output: &str) -> Option<PullRef> {
    if call.name != "shell" || !call.args["command"].as_str().is_some_and(creates) {
        return None;
    }
    address(output)
}

/// Whether `history` holds the call that opened `pull`. A mention of its address is not evidence.
#[must_use]
pub fn opened(history: &[Message], pull: &PullRef) -> bool {
    history.iter().flat_map(|m| &m.tool_calls).any(|call| {
        history
            .iter()
            .find(|m| m.role == Role::Tool && m.tool_call_id.as_deref() == Some(call.id.as_str()))
            .filter(|result| !result.failed())
            .and_then(|result| created_by(call, &result.text))
            .is_some_and(|made| {
                made.number == pull.number && made.repo.eq_ignore_ascii_case(&pull.repo)
            })
    })
}

/// A model's id without the maker in front or the variant behind: `anthropic/claude-x:free` is `claude-x`.
fn bare(model: &str) -> String {
    let id = model.rsplit('/').next().unwrap_or(model);
    id.split(':')
        .next()
        .unwrap_or(id)
        .trim()
        .to_ascii_lowercase()
}

/// Whether two ids are the same model, however it is reached.
#[must_use]
pub fn same_model(one: &str, other: &str) -> bool {
    bare(one) == bare(other)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn shell(command: &str) -> ToolCall {
        ToolCall {
            id: "c".into(),
            name: "shell".into(),
            args: json!({ "command": command }),
        }
    }

    fn said(command: &str, output: &str, failed: bool) -> Vec<Message> {
        vec![
            Message::assistant(String::new(), vec![shell(command)]),
            Message::tool_result("c", output).failing(failed),
        ]
    }

    #[test]
    fn only_the_call_that_opened_the_pull_request_counts() {
        let pull = PullRef {
            repo: "me/app".into(),
            number: 12,
        };
        let url = "https://github.com/me/app/pull/12\n";
        assert!(opened(
            &said("gh pr create --draft --title x", url, false),
            &pull
        ));
        assert!(opened(&said("cd sub; gh.exe pr create", url, false), &pull));
        assert!(opened(
            &said("gh api repos/me/app/pulls -f title=x -f head=y", url, false),
            &pull
        ));
        // Reading it, mentioning it, a failed create and another number are not evidence.
        assert!(!opened(&said("gh pr view 12", url, false), &pull));
        assert!(!opened(
            &said("echo see the pr create docs", url, false),
            &pull
        ));
        assert!(!opened(&said("gh pr create", url, true), &pull));
        assert!(!opened(
            &said("gh pr create", "https://github.com/me/app/pull/120", false),
            &pull
        ));
        assert!(!opened(
            &said(
                "gh pr create",
                "https://github.com/other/app/pull/12",
                false
            ),
            &pull
        ));
    }

    #[test]
    fn the_same_model_by_another_road_is_the_same_model() {
        assert!(same_model("anthropic/claude-sonnet-5", "claude-sonnet-5"));
        assert!(same_model("qwen/qwen3:free", "Qwen3"));
        assert!(!same_model("claude-sonnet-5", "claude-opus-5"));
        assert!(!same_model("gpt-5", "gpt-5-mini"));
    }
}
