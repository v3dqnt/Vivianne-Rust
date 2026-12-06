//! The repository at a glance: the branch, its remote, how far it is from the upstream and the moves that follow,
//! then what GitHub says about it.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use vivianne_tools::git::{self, Attention, Direction, Summary};

use super::merge::{Merging, Message};
pub use super::status::{BranchPr, Checks, Github, PrState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Move {
    Pull,
    Push,
    Sync,
}

impl Move {
    fn label(self) -> &'static str {
        match self {
            Self::Pull => "Pull",
            Self::Push => "Push",
            Self::Sync => "Sync",
        }
    }

    fn direction(self) -> Direction {
        match self {
            Self::Pull => Direction::Pull,
            Self::Push => Direction::Push,
            Self::Sync => Direction::Both,
        }
    }
}

/// The pull or push this branch needs, if any.
fn needed(s: &Summary) -> Option<Move> {
    match (s.upstream.is_some(), s.behind > 0, s.ahead > 0) {
        (true, true, true) => Some(Move::Sync),
        (true, true, false) => Some(Move::Pull),
        (true, false, true) => Some(Move::Push),
        _ => None,
    }
}

/// A pull request that can be opened from this branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPull {
    pub branch: String,
    pub base: String,
    /// The branch is pushed first.
    pub needs_push: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Local {
    pub folder: String,
    /// Empty when the head is detached.
    pub branch: String,
    pub local_branches: usize,
    pub ahead: u32,
    pub behind: u32,
    pub changed: u32,
    pub remote: Option<String>,
    /// `owner/name` when the remote is on GitHub, and where to see it.
    pub github_name: Option<String>,
    pub github_url: Option<String>,
    pub sync: Option<Move>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub local: Local,
    pub github: Github,
    /// `red`, `amber`, or nothing.
    pub attention: Option<&'static str>,
    pub new_pull: Option<NewPull>,
    /// What to ask the agent when the pull request's checks fail.
    pub fix_checks: Option<String>,
}

fn folder_name(root: &str) -> String {
    Path::new(root)
        .file_name()
        .map_or_else(|| root.to_owned(), |n| n.to_string_lossy().into_owned())
}

fn new_pull(s: &Summary, github: &Github) -> Option<NewPull> {
    let on_default = s.default_branch.as_deref() == Some(s.branch.as_str());
    let open = github
        .pr
        .as_ref()
        .is_some_and(|pr| pr.state == PrState::Open);
    (github.repo.is_some() && !on_default && !open && !s.branch.is_empty()).then(|| NewPull {
        branch: s.branch.clone(),
        base: s
            .default_branch
            .clone()
            .unwrap_or_else(|| "main".to_owned()),
        needs_push: s.upstream.is_none() || s.ahead > 0,
    })
}

fn fix_checks(github: &Github) -> Option<String> {
    github.pr.as_ref().filter(|pr| pr.checks == Checks::Failing).map(|pr| {
        format!(
            "The checks on pull request #{} are failing: {}. Read the failing runs' logs with the github tool (actions run / checks), find the cause, fix it on this branch, commit, push, and tell me when the checks pass.",
            pr.number,
            pr.failing.join(", ")
        )
    })
}

fn attention(s: &Summary, github: &Github) -> Option<&'static str> {
    let failing = github
        .pr
        .as_ref()
        .is_some_and(|pr| pr.checks == Checks::Failing);
    s.attention(failing).map(|a| match a {
        Attention::Red => "red",
        Attention::Amber => "amber",
    })
}

/// The overview from what was read.
fn put_together(local: Local, summary: &Summary, github: Github) -> Overview {
    Overview {
        attention: attention(summary, &github),
        new_pull: new_pull(summary, &github),
        fix_checks: fix_checks(&github),
        local,
        github,
    }
}

#[derive(Default)]
struct Kept {
    /// The branch GitHub was last asked about, and what it said.
    github: Option<(String, Github)>,
    merging: Option<(u64, Merging)>,
}

/// A folder's repository, as its pages keep it.
pub struct Repository {
    root: String,
    kept: Mutex<Kept>,
}

impl std::fmt::Debug for Repository {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Repository")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl Repository {
    #[must_use]
    pub fn new(root: &str) -> Self {
        Self {
            root: root.to_owned(),
            kept: Mutex::default(),
        }
    }

    #[must_use]
    pub fn root(&self) -> &str {
        &self.root
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The overview, or `None` when the folder is not in a repository. GitHub is asked when `ask_github`, and by
    /// itself when the branch has moved.
    pub async fn overview(&self, ask_github: bool) -> Option<Overview> {
        let root = self.root.as_str();
        let summary = git::summary(root).await?;
        let (remote, branches) = (git::remote(root).await, git::branches(root).await);
        let last = self.kept().github.clone();
        let github = match last {
            Some((branch, github)) if !ask_github && branch == summary.branch => github,
            _ => {
                let github = super::status::fetch(root.to_owned(), summary.branch.clone()).await;
                self.kept().github = Some((summary.branch.clone(), github.clone()));
                github
            }
        };
        let on_github = remote
            .as_ref()
            .and_then(|r| r.github_repo.clone().zip(r.github_url()));
        let local = Local {
            folder: folder_name(root),
            branch: summary.branch.clone(),
            local_branches: branches.iter().filter(|b| !b.is_remote).count(),
            ahead: summary.ahead,
            behind: summary.behind,
            changed: summary.changed(),
            remote: remote.map(|r| r.url),
            github_name: on_github.as_ref().map(|(name, _)| name.clone()),
            github_url: on_github.map(|(_, url)| url),
            sync: needed(&summary),
        };
        Some(put_together(local, &summary, github))
    }

    /// Reads what a squash of pull request `number` would say, and keeps it until it is merged.
    pub async fn prepare_merge(&self, number: u64) -> Result<Message, String> {
        let merging = super::merge::prepare(&self.root, number).await?;
        let message = merging.message();
        self.kept().merging = Some((number, merging));
        Ok(message)
    }

    /// Merges the pull request whose message was last prepared.
    pub async fn merge(
        &self,
        number: u64,
        headline: &str,
        body: &str,
        auto: bool,
    ) -> Result<String, String> {
        let merging = self
            .kept()
            .merging
            .as_ref()
            .filter(|(n, _)| *n == number)
            .map(|(_, m)| m.clone());
        let merging = merging.ok_or("Read the merge message first.")?;
        let said = merging.merge(headline, body, auto).await?;
        self.kept().merging = None;
        Ok(said)
    }
}

/// Pulls, pushes or both, and says what happened.
pub async fn sync(root: &str, wanted: Move) -> Result<String, String> {
    git::sync(root, wanted.direction())
        .await
        .map(|said| format!("{}: {said}", wanted.label()))
}

/// Switches to a branch, or to pull request `pr`'s head. A branch another folder already has stays there.
pub async fn check_out(root: &str, branch: &str, pr: Option<u64>) -> Result<String, String> {
    let folder = git::checkout(root, branch, pr).await?;
    Ok(if folder == root {
        format!("Checked out {branch}")
    } else {
        format!("{branch} is checked out in its own folder: {folder}")
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullDraft {
    pub branch: String,
    pub base: String,
    pub needs_push: bool,
    pub title: String,
    pub body: String,
    pub draft: bool,
}

/// Opens a pull request, pushing the branch first when it needs it.
pub async fn open_pull(root: &str, wanted: &PullDraft) -> Result<String, String> {
    let title = wanted.title.trim();
    if title.is_empty() {
        return Err("Give the pull request a title.".to_owned());
    }
    if wanted.needs_push {
        git::sync(root, Direction::Push).await?;
    }
    let body = serde_json::json!({
        "title": title, "body": wanted.body.trim(), "head": wanted.branch, "base": wanted.base, "draft": wanted.draft,
    });
    let made = super::github::call(
        root.to_owned(),
        "/repos/{repo}/pulls".to_owned(),
        "POST",
        Some(body),
        false,
    )
    .await?;
    Ok(format!(
        "Opened pull request #{}",
        super::github::n(&made, "number")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(upstream: bool, behind: u32, ahead: u32) -> Summary {
        Summary {
            branch: "work".to_owned(),
            upstream: upstream.then(|| "origin/work".to_owned()),
            default_branch: Some("main".to_owned()),
            behind,
            ahead,
            ..Summary::default()
        }
    }

    #[test]
    fn the_branch_is_offered_the_move_it_needs() {
        assert_eq!(needed(&summary(true, 1, 1)), Some(Move::Sync));
        assert_eq!(needed(&summary(true, 1, 0)), Some(Move::Pull));
        assert_eq!(needed(&summary(true, 0, 1)), Some(Move::Push));
        assert_eq!(needed(&summary(true, 0, 0)), None);
        assert_eq!(needed(&summary(false, 0, 1)), None);
    }

    #[test]
    fn a_pull_request_is_offered_off_the_default_branch_when_none_is_open() {
        let github = Github {
            repo: Some("o/r".to_owned()),
            ..Github::default()
        };
        let offered = new_pull(&summary(true, 0, 0), &github).expect("offered");
        assert_eq!((offered.base.as_str(), offered.needs_push), ("main", false));
        assert!(
            new_pull(&summary(false, 0, 0), &github)
                .expect("offered")
                .needs_push
        );
        assert_eq!(new_pull(&summary(true, 0, 0), &Github::default()), None);
        let on_main = Summary {
            branch: "main".to_owned(),
            ..summary(true, 0, 0)
        };
        assert_eq!(new_pull(&on_main, &github), None);
    }

    #[tokio::test]
    async fn nothing_is_merged_before_its_message_is_read() {
        let repository = Repository::new(".");
        assert_eq!(
            repository.merge(1, "h", "b", false).await,
            Err("Read the merge message first.".to_owned())
        );
    }

    #[test]
    fn failing_checks_give_the_agent_something_to_do() {
        let pr = BranchPr {
            number: 4,
            state: PrState::Open,
            draft: false,
            url: String::new(),
            checks: Checks::Failing,
            failing: vec!["test".to_owned(), "lint".to_owned()],
        };
        let github = Github {
            repo: Some("o/r".to_owned()),
            pr: Some(pr),
            ..Github::default()
        };
        assert!(
            fix_checks(&github)
                .expect("asked")
                .starts_with("The checks on pull request #4 are failing: test, lint.")
        );
        assert_eq!(new_pull(&summary(true, 0, 0), &github), None);
        assert_eq!(attention(&summary(true, 0, 0), &github), Some("red"));
        assert_eq!(fix_checks(&Github::default()), None);
    }
}
