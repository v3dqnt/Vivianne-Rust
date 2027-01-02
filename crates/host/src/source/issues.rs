//! GitHub issues: the list, one with its comments, a new one, and closing or reopening.

use serde::Serialize;
use serde_json::Value;
use vivianne_tools::git::time;

use super::github::{self, Listing, Said, at, call, get, hit_cap, list, n, s, under};

/// Issues asked for in one page (pull requests among them, which are then left out).
pub(super) const PER_PAGE: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Label {
    pub name: String,
    /// Six hex digits, or empty.
    pub color: String,
}

fn labels(issue: &Value) -> Vec<Label> {
    under(issue, "labels")
        .iter()
        .map(|l| {
            let color = s(l, "color");
            let hex = color.len() == 6 && color.bytes().all(|b| b.is_ascii_hexdigit());
            Label {
                name: s(l, "name").to_owned(),
                color: if hex { color.to_owned() } else { String::new() },
            }
        })
        .collect()
}

/// A pull request that closes an issue, or a branch made for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Linked {
    pub pulls: Vec<LinkedPull>,
    pub branches: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkedPull {
    pub number: i64,
    pub title: String,
    /// `open`, `draft`, `merged` or `closed`.
    pub state: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub number: i64,
    pub title: String,
    pub open: bool,
    pub author: String,
    pub comments: i64,
    pub updated: String,
    pub labels: Vec<Label>,
    pub assignees: Vec<String>,
    /// As GitHub wrote them, for sorting.
    pub created_at: String,
    pub updated_at: String,
    /// What the issue is linked to; `None` when GitHub's GraphQL was out of reach.
    pub linked: Option<Linked>,
}

fn row(issue: &Value, now: i64) -> Row {
    Row {
        number: n(issue, "number"),
        title: s(issue, "title").to_owned(),
        open: s(issue, "state") == "open",
        author: at(issue, &["user", "login"]).to_owned(),
        comments: n(issue, "comments"),
        updated: time::ago(s(issue, "updated_at"), now),
        labels: labels(issue),
        assignees: under(issue, "assignees")
            .iter()
            .map(|a| s(a, "login").to_owned())
            .collect(),
        created_at: s(issue, "created_at").to_owned(),
        updated_at: s(issue, "updated_at").to_owned(),
        linked: None,
    }
}

/// A page of GitHub's issues, which lists pull requests among them.
fn listing(found: &Value, now: i64) -> Listing<Row> {
    Listing {
        rows: list(found)
            .iter()
            .filter(|i| i.get("pull_request").is_none())
            .map(|i| row(i, now))
            .collect(),
        capped: hit_cap(list(found).len(), PER_PAGE),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Detail {
    pub row: Row,
    pub url: String,
    pub opened: String,
    /// Markdown.
    pub body: String,
    pub comments: Vec<Said>,
    /// Why the comments could not be read.
    pub problem: Option<String>,
    /// Pull requests and branches linked to it; `None` when GitHub could not say.
    pub linked: Option<Linked>,
}

/// The issues, open or closed, with what each is linked to when GraphQL can say it, else the plain list.
pub async fn open_list(root: &str, closed: bool) -> Result<super::issues_graph::Page, String> {
    if let Ok(found) = super::issues_graph::page(root, closed).await {
        return Ok(found);
    }
    let state = if closed { "closed" } else { "open" };
    let found = get(
        root,
        format!("/repos/{{repo}}/issues?state={state}&per_page={PER_PAGE}&sort=updated"),
    )
    .await?;
    let plain = listing(&found, time::now());
    Ok(super::issues_graph::Page {
        rows: plain.rows,
        capped: plain.capped,
        viewer: None,
    })
}

pub async fn read(root: &str, number: u64) -> Result<Detail, String> {
    let (issue, comments) = futures::join!(
        get(root, format!("/repos/{{repo}}/issues/{number}")),
        get(
            root,
            format!("/repos/{{repo}}/issues/{number}/comments?per_page=100")
        ),
    );
    let (issue, now) = (issue?, time::now());
    let linked = super::issues_graph::linked_of(root, number).await.ok();
    let (comments, problem) = match comments {
        Ok(v) => (
            list(&v).iter().map(|c| github::said(c, now)).collect(),
            None,
        ),
        Err(why) => (Vec::new(), Some(why)),
    };
    Ok(Detail {
        row: row(&issue, now),
        url: s(&issue, "html_url").to_owned(),
        opened: time::ago(s(&issue, "created_at"), now),
        body: s(&issue, "body").to_owned(),
        comments,
        problem,
        linked,
    })
}

/// Files a new issue and gives its number.
pub async fn create(root: &str, title: &str) -> Result<i64, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("Give the issue a title.".to_owned());
    }
    let body = serde_json::json!({ "title": title });
    let made = call(
        root.to_owned(),
        "/repos/{repo}/issues".to_owned(),
        "POST",
        Some(body),
        false,
    )
    .await?;
    Ok(n(&made, "number"))
}

pub async fn set_open(root: &str, number: u64, open: bool) -> Result<(), String> {
    github::set_state(root, format!("/repos/{{repo}}/issues/{number}"), open).await
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn pull_requests_are_left_out_of_the_issues() {
        let found = json!([
            { "number": 1, "title": "bug", "state": "open", "labels": [{ "name": "a", "color": "ff0000" }, { "name": "b", "color": "red" }] },
            { "number": 2, "pull_request": {} },
        ]);
        let page = listing(&found, 0);
        assert_eq!(page.rows.len(), 1);
        assert!(!page.capped);
        let colors: Vec<&str> = page.rows[0]
            .labels
            .iter()
            .map(|l| l.color.as_str())
            .collect();
        assert_eq!(colors, ["ff0000", ""]);
    }

    #[tokio::test]
    async fn an_issue_needs_a_title() {
        assert_eq!(
            create(".", " ").await,
            Err("Give the issue a title.".to_owned())
        );
    }
}
