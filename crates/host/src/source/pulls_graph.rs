//! The pull request list read with GraphQL, so each row says its checks, review decision, conflicts and size without
//! a request of its own: one call for the page, however many rows (GitHub's REST list has none of it).

use serde::Serialize;
use serde_json::{Value, json};
use vivianne_tools::git::time;

use super::github::{self, at, call, flag, hit_cap, list, n, s, under};
use super::pulls::{Extra, Row, State};

/// Pull requests asked for in one page.
const PER_PAGE: usize = 50;

const QUERY: &str = "query($owner:String!,$name:String!,$states:[PullRequestState!]){viewer{login} repository(owner:$owner,name:$name){pullRequests(states:$states,first:50,orderBy:{field:UPDATED_AT,direction:DESC}){nodes{number title isDraft state merged updatedAt headRefName additions deletions changedFiles reviewDecision mergeable author{login} reviewRequests(first:20){nodes{requestedReviewer{... on User{login}}}} commits(last:1){nodes{commit{statusCheckRollup{state}}}}}}}}";

/// One page of the list, and who is asking (so a page can tell their own pull requests from others').
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page {
    pub rows: Vec<Row>,
    pub capped: bool,
    pub viewer: Option<String>,
}

fn checks(rollup: &str) -> &'static str {
    match rollup {
        "SUCCESS" => "passing",
        "FAILURE" | "ERROR" => "failing",
        "PENDING" | "EXPECTED" => "running",
        _ => "none",
    }
}

fn decision(word: &str) -> &'static str {
    match word {
        "APPROVED" => "approved",
        "CHANGES_REQUESTED" => "changes",
        "REVIEW_REQUIRED" => "required",
        _ => "none",
    }
}

fn mergeable(word: &str) -> &'static str {
    match word {
        "MERGEABLE" => "yes",
        "CONFLICTING" => "no",
        _ => "unknown",
    }
}

fn state(node: &Value) -> State {
    if flag(node, "merged") {
        State::Merged
    } else if s(node, "state") == "CLOSED" {
        State::Closed
    } else if flag(node, "isDraft") {
        State::Draft
    } else {
        State::Open
    }
}

fn row(node: &Value, viewer: &str, now: i64) -> Row {
    let author = at(node, &["author", "login"]).to_owned();
    let rollup = under(node.pointer("/commits").unwrap_or(&Value::Null), "nodes")
        .first()
        .map_or("", |c| at(c, &["commit", "statusCheckRollup", "state"]));
    let requested = under(
        node.pointer("/reviewRequests").unwrap_or(&Value::Null),
        "nodes",
    )
    .iter()
    .any(|r| !viewer.is_empty() && at(r, &["requestedReviewer", "login"]) == viewer);
    Row {
        number: n(node, "number"),
        title: s(node, "title").to_owned(),
        state: state(node),
        updated: time::ago(s(node, "updatedAt"), now),
        branch: s(node, "headRefName").to_owned(),
        extra: Some(Extra {
            added: n(node, "additions"),
            removed: n(node, "deletions"),
            files: n(node, "changedFiles"),
            checks: checks(rollup),
            decision: decision(s(node, "reviewDecision")),
            mergeable: mergeable(s(node, "mergeable")),
            requested,
            mine: !viewer.is_empty() && author == viewer,
        }),
        author,
    }
}

/// The page in GitHub's GraphQL answer.
///
/// # Errors
/// GraphQL answers `200` with an `errors` list when it refuses: that is a failure here.
pub fn parse(answer: &Value, now: i64) -> Result<Page, String> {
    if let Some(errors) = answer.get("errors") {
        let first = list(errors).first().map_or("", |e| s(e, "message"));
        return Err(format!("GitHub's GraphQL refused: {first}"));
    }
    let data = answer.get("data").ok_or("GitHub's GraphQL gave no data.")?;
    let viewer = at(data, &["viewer", "login"]).to_owned();
    let nodes = data
        .pointer("/repository/pullRequests/nodes")
        .ok_or("GitHub's GraphQL gave no pull requests.")?;
    let rows: Vec<Row> = list(nodes).iter().map(|v| row(v, &viewer, now)).collect();
    Ok(Page {
        capped: hit_cap(rows.len(), PER_PAGE),
        rows,
        viewer: (!viewer.is_empty()).then_some(viewer),
    })
}

/// `owner` and `name` of the folder's repository.
pub(super) async fn split(root: &str) -> Result<(String, String), String> {
    let both = github::repository(root).await?;
    let (owner, name) = both.split_once('/').ok_or("The repository has no owner.")?;
    Ok((owner.to_owned(), name.to_owned()))
}

/// One request for the page of open or closed pull requests.
///
/// # Errors
/// GitHub or the network refused, or GraphQL did.
pub async fn page(root: &str, closed: bool) -> Result<Page, String> {
    let (owner, name) = split(root).await?;
    let states = if closed {
        json!(["CLOSED", "MERGED"])
    } else {
        json!(["OPEN"])
    };
    let body =
        json!({ "query": QUERY, "variables": { "owner": owner, "name": name, "states": states } });
    let answer = call(
        root.to_owned(),
        "/graphql".to_owned(),
        "POST",
        Some(body),
        false,
    )
    .await?;
    parse(&answer, time::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(number: i64, extra: &Value) -> Value {
        let mut base = json!({
            "number": number, "title": "t", "isDraft": false, "state": "OPEN", "merged": false,
            "updatedAt": "2026-01-01T00:00:00Z", "headRefName": "b", "additions": 3, "deletions": 1,
            "changedFiles": 2, "reviewDecision": null, "mergeable": "MERGEABLE",
            "author": { "login": "sam" }, "reviewRequests": { "nodes": [] },
            "commits": { "nodes": [{ "commit": { "statusCheckRollup": { "state": "SUCCESS" } } }] }
        });
        if let (Some(base), Some(extra)) = (base.as_object_mut(), extra.as_object()) {
            base.extend(extra.clone());
        }
        base
    }

    fn page(nodes: &[Value]) -> Value {
        json!({ "data": { "viewer": { "login": "me" }, "repository": { "pullRequests": { "nodes": nodes } } } })
    }

    #[test]
    fn a_row_says_its_checks_decision_conflicts_size_and_whose_it_is() {
        let found = parse(
            &page(&[
                node(1, &json!({ "author": { "login": "me" }, "reviewDecision": "CHANGES_REQUESTED", "mergeable": "CONFLICTING",
                    "commits": { "nodes": [{ "commit": { "statusCheckRollup": { "state": "FAILURE" } } }] } })),
                node(2, &json!({ "reviewRequests": { "nodes": [{ "requestedReviewer": { "login": "me" } }, { "requestedReviewer": {} }] },
                    "commits": { "nodes": [{ "commit": { "statusCheckRollup": null } }] } })),
                node(3, &json!({ "isDraft": true })),
            ]),
            0,
        )
        .unwrap();
        assert_eq!(found.viewer.as_deref(), Some("me"));
        let extras: Vec<_> = found
            .rows
            .iter()
            .map(|r| r.extra.clone().unwrap())
            .collect();
        assert_eq!(
            (
                extras[0].checks,
                extras[0].decision,
                extras[0].mergeable,
                extras[0].mine
            ),
            ("failing", "changes", "no", true)
        );
        assert_eq!(
            (extras[1].checks, extras[1].requested, extras[1].mine),
            ("none", true, false)
        );
        assert_eq!(
            (extras[0].added, extras[0].removed, extras[0].files),
            (3, 1, 2)
        );
        assert_eq!(found.rows[2].state, State::Draft);
        assert!(!found.capped);
    }

    #[test]
    fn a_graphql_refusal_with_a_200_is_a_failure_so_the_plain_list_is_used() {
        let refused = json!({ "errors": [{ "message": "Field 'x' doesn't exist" }] });
        assert!(parse(&refused, 0).is_err_and(|why| why.contains("doesn't exist")));
        assert!(parse(&json!({}), 0).is_err());
        assert!(parse(&json!({ "data": {} }), 0).is_err());
    }

    #[test]
    fn nobody_is_the_viewer_when_the_answer_names_none() {
        let mut answer = page(&[node(1, &json!({}))]);
        answer["data"]["viewer"] = Value::Null;
        let found = parse(&answer, 0).unwrap();
        assert_eq!(found.viewer, None);
        assert!(!found.rows[0].extra.clone().unwrap().mine);
    }
}
