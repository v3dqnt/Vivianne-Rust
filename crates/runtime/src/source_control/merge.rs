//! Squash merging a GitHub pull request, and turning its auto-merge on, with a message of our own. It goes through
//! GraphQL, whose `commitBody` is the commit's body (REST describes its `commit_message` as added to GitHub's).
//! Left alone: base branches with a merge queue (GitHub ignores the message there) and stacked pull requests.

use serde_json::{Value, json};
use vivianne_tools::git::github;

use super::credits::{self, Commit, Draft, Squash};
use super::settings;

/// The most commit pages read: GitHub lists at most 250 commits of a pull request.
const PAGES: u32 = 3;

/// Whether a merge or an auto-merge may be asked of GitHub for a project: not when its GitHub switch is off.
fn allow_github(github_on: bool) -> Result<(), String> {
    if github_on {
        Ok(())
    } else {
        Err("GitHub is turned off for this project in Settings > Source control.".to_owned())
    }
}

/// The project's GitHub switch, read once per call; a project with it off is never asked of GitHub.
fn github_switch(cwd: &str) -> Result<(), String> {
    allow_github(settings::effective(std::path::Path::new(cwd)).github)
}

/// A pull request ready to be merged with our message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub id: String,
    /// The commit the message was written for; the merge is refused if the branch has moved.
    pub head: String,
    pub draft: Draft,
    /// Why GitHub will not use a message of ours, when it will not.
    pub left_alone: Option<&'static str>,
}

fn text(value: &Value, pointer: &str) -> String {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[allow(clippy::ref_option)]
async fn get(token: &Option<String>, cwd: &str, path: &str) -> Result<Value, String> {
    github::request(token.clone(), cwd, path, "GET", None, false).await
}

#[allow(clippy::ref_option)]
async fn graphql(
    token: &Option<String>,
    cwd: &str,
    query: &str,
    variables: Value,
) -> Result<Value, String> {
    let body = json!({ "query": query, "variables": variables });
    let answer =
        github::request(token.clone(), cwd, "/graphql", "POST", Some(&body), false).await?;
    // GraphQL says what went wrong in a successful response.
    match answer.pointer("/errors/0/message").and_then(Value::as_str) {
        Some(why) => Err(why.to_owned()),
        None => Ok(answer),
    }
}

fn commit(value: &Value) -> Commit {
    Commit {
        message: text(value, "/commit/message"),
        name: text(value, "/commit/author/name"),
        mail: text(value, "/commit/author/email"),
        login: text(value, "/author/login"),
    }
}

/// Reads what a squash of pull request `number` would say, without agent credits.
///
/// # Errors
/// GitHub cannot be read.
pub async fn prepare(cwd: &str, number: u64) -> Result<Prepared, String> {
    github_switch(cwd)?;
    let token = vivianne_ai::host::stored_api_key("github");
    let repo = get(&token, cwd, "/repos/{repo}").await?;
    let pull = get(&token, cwd, &format!("/repos/{{repo}}/pulls/{number}")).await?;
    let me = get(&token, cwd, "/user").await?;
    let mut commits = Vec::new();
    for page in 1..=PAGES {
        let path = format!("/repos/{{repo}}/pulls/{number}/commits?per_page=100&page={page}");
        let found = get(&token, cwd, &path).await?;
        let found = found.as_array().cloned().unwrap_or_default();
        commits.extend(found.iter().map(commit));
        if found.len() < 100 {
            break;
        }
    }
    let id = text(&pull, "/node_id");
    let queue = graphql(
        &token,
        cwd,
        "query($id: ID!) { node(id: $id) { ... on PullRequest { isMergeQueueEnabled } } }",
        json!({ "id": id }),
    )
    .await?;
    let left_alone = if queue
        .pointer("/data/node/isMergeQueueEnabled")
        .and_then(Value::as_bool)
        == Some(true)
    {
        Some("The base branch has a merge queue, so GitHub writes the message itself.")
    } else if pull.get("stack").is_some_and(|s| !s.is_null()) {
        Some("This pull request is part of a stack, which is left as GitHub has it.")
    } else {
        None
    };
    let draft = credits::draft(&Squash {
        number,
        title: text(&pull, "/title"),
        body: text(&pull, "/body"),
        title_from: text(&repo, "/squash_merge_commit_title"),
        body_from: text(&repo, "/squash_merge_commit_message"),
        merger: text(&me, "/login"),
        commits,
    });
    Ok(Prepared {
        id,
        head: text(&pull, "/head/sha"),
        draft,
        left_alone,
    })
}

const MERGE: &str = "mutation($input: MergePullRequestInput!) { mergePullRequest(input: $input) { pullRequest { mergeCommit { message } } } }";
const AUTO: &str = "mutation($input: EnablePullRequestAutoMergeInput!) { enablePullRequestAutoMerge(input: $input) { pullRequest { number } } }";

fn input(prepared: &Prepared) -> Value {
    let mut input = json!({ "pullRequestId": prepared.id, "mergeMethod": "SQUASH", "expectedHeadOid": prepared.head });
    if prepared.left_alone.is_none() {
        input["commitHeadline"] = json!(prepared.draft.headline);
        input["commitBody"] = json!(prepared.draft.body);
    }
    input
}

/// What to say after a merge, given the message the merge commit ended up with.
fn after(message: &str) -> String {
    match credits::strip(message).removed {
        0 => "Merged.".to_owned(),
        n => format!(
            "Merged, but GitHub kept {n} agent credit line(s) in the commit. Existing commits are not rewritten."
        ),
    }
}

/// Squash merges `prepared`, or with `auto` has GitHub do so when its checks pass. Says what happened.
///
/// # Errors
/// GitHub refuses: the branch moved, checks are required, auto-merge is off for the repository, and so on.
pub async fn merge(cwd: &str, prepared: &Prepared, auto: bool) -> Result<String, String> {
    github_switch(cwd)?;
    let token = vivianne_ai::host::stored_api_key("github");
    let variables = json!({ "input": input(prepared) });
    if auto {
        graphql(&token, cwd, AUTO, variables).await?;
        return Ok(
            "Auto-merge is on. The message is as it was just now: later commits are not in it."
                .to_owned(),
        );
    }
    let answer = graphql(&token, cwd, MERGE, variables).await?;
    Ok(after(&text(
        &answer,
        "/data/mergePullRequest/pullRequest/mergeCommit/message",
    )))
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod switch_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_sent_only_where_github_will_use_it() {
        let mut prepared = Prepared {
            id: "PR_1".into(),
            head: "abc".into(),
            draft: Draft {
                headline: "T (#1)".into(),
                body: "b".into(),
                removed: 1,
            },
            left_alone: None,
        };
        let sent = input(&prepared);
        assert_eq!(
            (sent["mergeMethod"].as_str(), sent["commitBody"].as_str()),
            (Some("SQUASH"), Some("b"))
        );
        assert_eq!(sent["expectedHeadOid"], "abc");
        prepared.left_alone = Some("queue");
        assert!(input(&prepared).get("commitBody").is_none());
        assert_eq!(after("T\n\nbody"), "Merged.");
        assert!(after("T\n\nCo-authored-by: X <noreply@anthropic.com>").contains("kept 1"));
    }
}
