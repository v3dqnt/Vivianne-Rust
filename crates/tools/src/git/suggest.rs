//! Part of `mod.rs`.

use super::{git, summary};

pub(super) const COMMIT_PROMPT: &str = "Write a git commit message for the diff below. First line: an imperative summary under 72 characters, no trailing period, no prefix like 'feat:' unless the repository's recent messages use them. Then a blank line and, only if the change needs it, a few short lines on why. Reply with the message only.";
pub(super) const PR_PROMPT: &str = "Write a pull request for the branch below, from its commits and diff stat. Reply as JSON: {\"title\": \"...\", \"body\": \"...\"}. Title: imperative, under 72 characters. Body in Markdown: ## What (2-5 bullets), ## Why (1-3 sentences), ## Testing (what was run or what should be checked). No preamble.";

/// What to ask a model to write a commit message or a pull request: its instructions and the material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestInput {
    pub system: &'static str,
    pub user: String,
    pub is_pr: bool,
}

pub(super) fn clip(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let end = (0..=max)
        .rev()
        .find(|i| text.is_char_boundary(*i))
        .unwrap_or(0);
    format!("{}\n… (cut)", &text[..end])
}

/// The material for a commit message (the staged diff, else everything) or, with `base`, a pull request.
///
/// # Errors
/// Not a repository, or nothing changed.
pub async fn suggest_input(
    dir: &str,
    pr: bool,
    base: Option<&str>,
) -> Result<SuggestInput, String> {
    if pr {
        let s = summary(dir)
            .await
            .ok_or("This folder isn't a git repository.")?;
        let base = base
            .map(str::to_owned)
            .or(s.default_branch.clone())
            .unwrap_or_else(|| "main".to_owned());
        let log = git(
            dir,
            &["log", "--format=- %s%n%b", &format!("origin/{base}..HEAD")],
        )
        .await
        .unwrap_or_default();
        let stat = git(dir, &["diff", "--stat", &format!("origin/{base}...HEAD")])
            .await
            .unwrap_or_default();
        let user = format!(
            "Branch: {}\nInto: {base}\n\nCommits:\n{}\n\nDiff stat:\n{}",
            s.branch,
            clip(&log, 6000),
            clip(&stat, 3000)
        );
        return Ok(SuggestInput {
            system: PR_PROMPT,
            user,
            is_pr: true,
        });
    }
    let staged = git(dir, &["diff", "--cached"]).await.unwrap_or_default();
    let diff = if staged.trim().is_empty() {
        git(dir, &["diff", "HEAD"]).await.unwrap_or_default()
    } else {
        staged
    };
    let untracked = git(dir, &["ls-files", "--others", "--exclude-standard"])
        .await
        .unwrap_or_default();
    if diff.trim().is_empty() && untracked.trim().is_empty() {
        return Err("Nothing has changed.".to_owned());
    }
    let recent = git(dir, &["log", "-8", "--format=%s"])
        .await
        .unwrap_or_default();
    let user = format!(
        "Recent messages here:\n{recent}\n\nNew files:\n{}\n\nDiff:\n{}",
        clip(&untracked, 2000),
        clip(&diff, 12000)
    );
    Ok(SuggestInput {
        system: COMMIT_PROMPT,
        user,
        is_pr: false,
    })
}

/// A model's reply as a title and a body: JSON for a pull request, else the first line and the rest.
#[must_use]
pub fn parse_suggestion(reply: &str, is_pr: bool, fallback_title: &str) -> (String, String) {
    if is_pr {
        let from = reply.find('{');
        let to = reply.rfind('}');
        if let (Some(from), Some(to)) = (from, to)
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(&reply[from..=to])
        {
            let text = |k: &str| {
                value
                    .get(k)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_owned()
            };
            return (text("title"), text("body"));
        }
        return (fallback_title.to_owned(), reply.trim().to_owned());
    }
    let reply = reply.trim().trim_matches('`').trim();
    match reply.split_once("\n\n") {
        Some((title, body)) => (title.trim().to_owned(), body.trim().to_owned()),
        None => (reply.to_owned(), String::new()),
    }
}
