//! Pull requests: the list, and one with its reviews, changed files and checks.

use serde::Serialize;
use serde_json::Value;
use vivianne_tools::git::time;

use super::github::{self, Listing, Said, at, flag, get, hit_cap, list, n, s, under};

/// Pull requests asked for in one page.
const PER_PAGE: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Open,
    Draft,
    Merged,
    Closed,
}

#[must_use]
pub fn state_of(pr: &Value) -> State {
    if !s(pr, "merged_at").is_empty() {
        State::Merged
    } else if s(pr, "state") == "closed" {
        State::Closed
    } else if flag(pr, "draft") {
        State::Draft
    } else {
        State::Open
    }
}

/// GitHub's patch for one file, with the headers a diff reader expects.
#[must_use]
pub fn whole_patch(name: &str, patch: &str) -> String {
    format!("diff --git a/{name} b/{name}\n--- a/{name}\n+++ b/{name}\n{patch}\n")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub number: i64,
    pub title: String,
    pub state: State,
    pub author: String,
    pub updated: String,
    pub branch: String,
    /// What the list could not say when GitHub's GraphQL was out of reach is `None`.
    pub extra: Option<Extra>,
}

/// What a list row says of a pull request's standing, read for every row in one request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Extra {
    pub added: i64,
    pub removed: i64,
    pub files: i64,
    /// `passing`, `failing`, `running` or `none`.
    pub checks: &'static str,
    /// `approved`, `changes`, `required` or `none`.
    pub decision: &'static str,
    /// `yes`, `no` (conflicts) or `unknown`.
    pub mergeable: &'static str,
    /// The person was asked to review it.
    pub requested: bool,
    /// The person opened it.
    pub mine: bool,
}

fn row(pr: &Value, now: i64) -> Row {
    Row {
        number: n(pr, "number"),
        title: s(pr, "title").to_owned(),
        state: state_of(pr),
        author: at(pr, &["user", "login"]).to_owned(),
        updated: time::ago(s(pr, "updated_at"), now),
        branch: at(pr, &["head", "ref"]).to_owned(),
        extra: None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pull {
    pub number: i64,
    pub title: String,
    pub state: State,
    pub url: String,
    pub author: String,
    pub opened: String,
    pub commits: i64,
    pub head: String,
    pub sha: String,
    pub base: String,
    pub added: i64,
    pub removed: i64,
    /// Markdown.
    pub body: String,
    /// `clean`, `dirty` (conflicts), `blocked`, `behind`, `unstable`, `unknown`, as GitHub says it.
    pub merge_state: String,
}

fn pull(pr: &Value, now: i64) -> Pull {
    Pull {
        number: n(pr, "number"),
        title: s(pr, "title").to_owned(),
        state: state_of(pr),
        url: s(pr, "html_url").to_owned(),
        author: at(pr, &["user", "login"]).to_owned(),
        opened: time::ago(s(pr, "created_at"), now),
        commits: n(pr, "commits"),
        head: at(pr, &["head", "ref"]).to_owned(),
        sha: at(pr, &["head", "sha"]).to_owned(),
        base: at(pr, &["base", "ref"]).to_owned(),
        added: n(pr, "additions"),
        removed: n(pr, "deletions"),
        body: s(pr, "body").to_owned(),
        merge_state: s(pr, "mergeable_state").to_owned(),
    }
}

fn review(v: &Value, now: i64) -> Said {
    let verb = match s(v, "state") {
        "APPROVED" => "approved",
        "CHANGES_REQUESTED" => "requested changes",
        _ => "reviewed",
    };
    Said {
        when: format!("{verb} {}", time::ago(s(v, "submitted_at"), now)),
        ..github::said(v, now)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct File {
    pub name: String,
    /// GitHub's word: `added`, `removed`, `modified`, `renamed`.
    pub status: String,
    pub added: i64,
    pub removed: i64,
    /// A unified diff of the file; `None` for a binary file or one too large for GitHub to show.
    pub diff: Option<String>,
}

fn file(v: &Value) -> File {
    let name = s(v, "filename").to_owned();
    File {
        diff: v
            .get("patch")
            .and_then(Value::as_str)
            .map(|patch| whole_patch(&name, patch)),
        status: s(v, "status").to_owned(),
        added: n(v, "additions"),
        removed: n(v, "deletions"),
        name,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub id: i64,
    pub name: String,
    pub status: String,
    pub conclusion: String,
    pub took: String,
    pub url: String,
}

fn check(v: &Value, now: i64) -> Check {
    Check {
        id: n(v, "id"),
        name: s(v, "name").to_owned(),
        status: s(v, "status").to_owned(),
        conclusion: s(v, "conclusion").to_owned(),
        took: time::duration(
            v.get("started_at").and_then(Value::as_str),
            v.get("completed_at").and_then(Value::as_str),
            now,
        ),
        url: s(v, "html_url").to_owned(),
    }
}

/// A part of a pull request that GitHub is asked for on its own: what it gave, or why not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part<T> {
    pub rows: Vec<T>,
    pub problem: Option<String>,
}

fn part<T>(answer: Result<Value, String>, read: impl Fn(&Value) -> Vec<T>) -> Part<T> {
    match answer {
        Ok(v) => Part {
            rows: read(&v),
            problem: None,
        },
        Err(why) => Part {
            rows: Vec::new(),
            problem: Some(why),
        },
    }
}

/// Who stands where after the reviews so far: the latest approval or request for changes of each person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub approved: Vec<String>,
    pub changes: Vec<String>,
}

#[must_use]
pub fn verdict(reviews: &Value) -> Verdict {
    let mut latest: Vec<(String, &str)> = Vec::new();
    for v in list(reviews) {
        let state = match s(v, "state") {
            "APPROVED" => "approved",
            "CHANGES_REQUESTED" => "changes",
            "DISMISSED" => "dismissed",
            _ => continue,
        };
        let who = at(v, &["user", "login"]).to_owned();
        latest.retain(|(other, _)| *other != who);
        latest.push((who, state));
    }
    let of = |wanted: &str| {
        latest
            .iter()
            .filter(|(_, state)| *state == wanted)
            .map(|(who, _)| who.clone())
            .collect()
    };
    Verdict {
        approved: of("approved"),
        changes: of("changes"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Detail {
    pub pull: Pull,
    pub verdict: Verdict,
    pub reviews: Part<Said>,
    pub files: Part<File>,
    pub checks: Part<Check>,
}

/// The pull requests, with each one's standing read in one request (GraphQL) and, when that cannot be had, the plain
/// list without it.
pub async fn open_list(root: &str, closed: bool) -> Result<super::pulls_graph::Page, String> {
    if let Ok(page) = super::pulls_graph::page(root, closed).await {
        return Ok(page);
    }
    let plain = plain_list(root, closed).await?;
    Ok(super::pulls_graph::Page {
        rows: plain.rows,
        capped: plain.capped,
        viewer: None,
    })
}

async fn plain_list(root: &str, closed: bool) -> Result<Listing<Row>, String> {
    let state = if closed { "closed" } else { "open" };
    let path = format!(
        "/repos/{{repo}}/pulls?state={state}&per_page={PER_PAGE}&sort=updated&direction=desc"
    );
    let found = get(root, path).await?;
    let now = time::now();
    Ok(Listing {
        rows: list(&found).iter().map(|v| row(v, now)).collect(),
        capped: hit_cap(list(&found).len(), PER_PAGE),
    })
}

pub async fn read(root: &str, number: u64) -> Result<Detail, String> {
    let (found, files, reviews) = futures::join!(
        get(root, format!("/repos/{{repo}}/pulls/{number}")),
        get(
            root,
            format!("/repos/{{repo}}/pulls/{number}/files?per_page=100")
        ),
        get(
            root,
            format!("/repos/{{repo}}/pulls/{number}/reviews?per_page=50")
        ),
    );
    let now = time::now();
    let found = pull(&found?, now);
    let checks = get(
        root,
        format!(
            "/repos/{{repo}}/commits/{}/check-runs?per_page=100",
            found.sha
        ),
    )
    .await;
    Ok(Detail {
        pull: found,
        verdict: reviews.as_ref().map(verdict).unwrap_or_default(),
        reviews: part(reviews, |v| {
            list(v).iter().map(|v| review(v, now)).collect()
        }),
        files: part(files, |v| list(v).iter().map(file).collect()),
        checks: part(checks, |v| {
            under(v, "check_runs")
                .iter()
                .map(|v| check(v, now))
                .collect()
        }),
    })
}

/// Reopens or closes a pull request.
pub async fn set_open(root: &str, number: u64, open: bool) -> Result<(), String> {
    github::set_state(root, format!("/repos/{{repo}}/pulls/{number}"), open).await
}

#[cfg(test)]
#[path = "pulls_tests.rs"]
mod tests;
