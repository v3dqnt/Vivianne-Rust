//! The issue list read with GraphQL: each issue with its labels, assignees, the pull requests that close it and the
//! branches made for it, in one request. The board's "In progress" is worked out from these, not kept anywhere.

use serde::Serialize;
use serde_json::{Value, json};
use vivianne_tools::git::time;

use super::github::{at, call, flag, hit_cap, list, n, s, under};
use super::issues::{Label, Linked, LinkedPull, PER_PAGE, Row};
use super::pulls_graph::split;

const PIECES: &str = "number title state createdAt updatedAt author{login} comments{totalCount} labels(first:20){nodes{name color}} assignees(first:10){nodes{login}} linkedBranches(first:5){nodes{ref{name}}} closedByPullRequestsReferences(first:5,includeClosedPrs:true){nodes{number title state isDraft}}";

/// One page of the list, and who is asking (so a page can show the issues assigned to them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page {
    pub rows: Vec<Row>,
    pub capped: bool,
    pub viewer: Option<String>,
}

fn nodes<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    under(v.get(key).unwrap_or(&Value::Null), "nodes")
}

fn linked(node: &Value) -> Linked {
    Linked {
        pulls: nodes(node, "closedByPullRequestsReferences")
            .iter()
            .map(|p| LinkedPull {
                number: n(p, "number"),
                title: s(p, "title").to_owned(),
                state: match (s(p, "state"), flag(p, "isDraft")) {
                    ("MERGED", _) => "merged",
                    ("CLOSED", _) => "closed",
                    (_, true) => "draft",
                    _ => "open",
                },
            })
            .collect(),
        branches: nodes(node, "linkedBranches")
            .iter()
            .map(|b| at(b, &["ref", "name"]).to_owned())
            .filter(|name| !name.is_empty())
            .collect(),
    }
}

fn row(node: &Value, now: i64) -> Row {
    Row {
        number: n(node, "number"),
        title: s(node, "title").to_owned(),
        open: s(node, "state") == "OPEN",
        author: at(node, &["author", "login"]).to_owned(),
        comments: node
            .pointer("/comments/totalCount")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        updated: time::ago(s(node, "updatedAt"), now),
        labels: nodes(node, "labels")
            .iter()
            .map(|l| {
                let color = s(l, "color");
                let hex = color.len() == 6 && color.bytes().all(|b| b.is_ascii_hexdigit());
                Label {
                    name: s(l, "name").to_owned(),
                    color: if hex { color.to_owned() } else { String::new() },
                }
            })
            .collect(),
        assignees: nodes(node, "assignees")
            .iter()
            .map(|a| s(a, "login").to_owned())
            .collect(),
        created_at: s(node, "createdAt").to_owned(),
        updated_at: s(node, "updatedAt").to_owned(),
        linked: Some(linked(node)),
    }
}

/// The page in GraphQL's answer.
///
/// # Errors
/// GraphQL answers `200` with an `errors` list when it refuses: that is a failure here.
pub fn parse(answer: &Value, now: i64) -> Result<Page, String> {
    if let Some(errors) = answer.get("errors") {
        let first = list(errors).first().map_or("", |e| s(e, "message"));
        return Err(format!("GitHub's GraphQL refused: {first}"));
    }
    let found = answer
        .pointer("/data/repository/issues/nodes")
        .ok_or("GitHub's GraphQL gave no issues.")?;
    let rows: Vec<Row> = list(found).iter().map(|v| row(v, now)).collect();
    let viewer = at(answer, &["data", "viewer", "login"]).to_owned();
    Ok(Page {
        capped: hit_cap(rows.len(), PER_PAGE),
        rows,
        viewer: (!viewer.is_empty()).then_some(viewer),
    })
}

pub(super) async fn page(root: &str, closed: bool) -> Result<Page, String> {
    let (owner, name) = split(root).await?;
    let states = if closed {
        json!(["CLOSED"])
    } else {
        json!(["OPEN"])
    };
    let query = "query($owner:String!,$name:String!,$states:[IssueState!]){viewer{login} repository(owner:$owner,name:$name){issues(first:100,states:$states,orderBy:{field:UPDATED_AT,direction:DESC}){nodes{PIECES}}}}".replace("PIECES", PIECES);
    let body =
        json!({ "query": query, "variables": { "owner": owner, "name": name, "states": states } });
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

/// What one issue is linked to.
pub(super) async fn linked_of(root: &str, number: u64) -> Result<Linked, String> {
    let (owner, name) = split(root).await?;
    let number = i64::try_from(number).map_err(|_| "That is not an issue number.".to_owned())?;
    let query = "query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){issue(number:$number){PIECES}}}".replace("PIECES", PIECES);
    let body =
        json!({ "query": query, "variables": { "owner": owner, "name": name, "number": number } });
    let answer = call(
        root.to_owned(),
        "/graphql".to_owned(),
        "POST",
        Some(body),
        false,
    )
    .await?;
    if answer.get("errors").is_some() {
        return Err("GitHub's GraphQL refused.".to_owned());
    }
    let issue = answer
        .pointer("/data/repository/issue")
        .ok_or("No such issue.")?;
    Ok(linked(issue))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_issue_says_its_assignees_and_the_pull_requests_and_branches_linked_to_it() {
        let answer = json!({ "data": { "viewer": { "login": "me" }, "repository": { "issues": { "nodes": [{
            "number": 5, "title": "t", "state": "OPEN", "createdAt": "2026-01-01T00:00:00Z", "updatedAt": "2026-01-02T00:00:00Z",
            "author": { "login": "sam" }, "comments": { "totalCount": 2 },
            "labels": { "nodes": [{ "name": "bug", "color": "ff0000" }, { "name": "x", "color": "zz" }] },
            "assignees": { "nodes": [{ "login": "me" }] },
            "linkedBranches": { "nodes": [{ "ref": { "name": "issue-5-t" } }, { "ref": null }] },
            "closedByPullRequestsReferences": { "nodes": [{ "number": 9, "title": "p", "state": "OPEN", "isDraft": true }] }
        }] } } } });
        let found = parse(&answer, 0).unwrap();
        assert_eq!(found.viewer.as_deref(), Some("me"));
        let one = &found.rows[0];
        assert_eq!((one.number, one.comments, one.open), (5, 2, true));
        assert_eq!(one.assignees, ["me"]);
        assert_eq!(one.labels[1].color, "");
        let linked = one.linked.clone().unwrap();
        assert_eq!(linked.branches, ["issue-5-t"]);
        assert_eq!(
            (linked.pulls[0].number, linked.pulls[0].state),
            (9, "draft")
        );
    }

    #[test]
    fn a_refusal_with_a_200_is_a_failure_so_the_plain_list_is_used() {
        assert!(parse(&json!({ "errors": [{ "message": "no field" }] }), 0).is_err());
        assert!(parse(&json!({ "data": null }), 0).is_err());
    }
}
