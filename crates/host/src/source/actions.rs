//! GitHub Actions: runs, a run's jobs and steps, a job's log, and re-running or cancelling. Besides the project's own
//! repository, others the person added can be watched.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use vivianne_tools::git::time;

use super::github::{Listing, call, hit_cap, n, s, under};
use super::logs::{change_repos, load_repos, log_tail, parse_repo};

/// Runs asked for in one page.
const PER_PAGE: usize = 60;

/// The repositories added beside the project's own.
#[must_use]
pub fn watched(root: &str) -> Vec<String> {
    load_repos(root)
}

/// Adds `owner/repo`, from what was typed or pasted, and gives it.
pub fn watch(root: &str, typed: &str) -> Result<String, String> {
    let repo = parse_repo(typed).ok_or("Type it as owner/repo.")?;
    change_repos(root, |all| {
        if !all.contains(&repo) {
            all.push(repo.clone());
        }
    })?;
    Ok(repo)
}

/// # Errors
/// The list cannot be read or written.
pub fn unwatch(root: &str, repo: &str) -> Result<(), String> {
    change_repos(root, |all| all.retain(|r| r != repo))
}

/// `path` for the repository shown: `None` is the project's own. Only an `owner/repo` is taken.
fn path_in(target: Option<&str>, tail: &str) -> Result<String, String> {
    let repo = match target {
        Some(typed) => parse_repo(typed).ok_or("That is not a repository.")?,
        None => "{repo}".to_owned(),
    };
    Ok(format!("/repos/{repo}/actions/{tail}"))
}

/// A run, a job or a step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stage {
    pub name: String,
    pub status: String,
    pub conclusion: String,
    pub took: String,
}

fn stage(v: &Value, started: &str, ended: &str, now: i64) -> Stage {
    Stage {
        name: s(v, "name").to_owned(),
        status: s(v, "status").to_owned(),
        conclusion: s(v, "conclusion").to_owned(),
        took: time::duration(
            v.get(started).and_then(Value::as_str),
            v.get(ended).and_then(Value::as_str),
            now,
        ),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: i64,
    pub title: String,
    pub workflow: String,
    pub number: i64,
    pub branch: String,
    pub event: String,
    pub commit: String,
    pub started: String,
    pub url: String,
    pub stage: Stage,
    pub moves: Vec<Move>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Move {
    Cancel,
    RerunFailed,
    Rerun,
}

impl Move {
    fn tail(self) -> &'static str {
        match self {
            Self::Cancel => "cancel",
            Self::RerunFailed => "rerun-failed-jobs",
            Self::Rerun => "rerun",
        }
    }
}

fn run(v: &Value, now: i64) -> Run {
    let live = s(v, "status") != "completed";
    let moves = if live {
        vec![Move::Cancel]
    } else if s(v, "conclusion") == "failure" {
        vec![Move::RerunFailed, Move::Rerun]
    } else {
        vec![Move::Rerun]
    };
    let title = if s(v, "display_title").is_empty() {
        s(v, "name")
    } else {
        s(v, "display_title")
    };
    let ended = if live { "" } else { "updated_at" };
    Run {
        id: n(v, "id"),
        title: title.to_owned(),
        workflow: s(v, "name").to_owned(),
        number: n(v, "run_number"),
        branch: s(v, "head_branch").to_owned(),
        event: s(v, "event").to_owned(),
        commit: s(v, "head_sha").chars().take(7).collect(),
        started: time::ago(s(v, "created_at"), now),
        url: s(v, "html_url").to_owned(),
        stage: stage(v, "run_started_at", ended, now),
        moves,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Job {
    pub id: i64,
    pub url: String,
    pub stage: Stage,
    pub steps: Vec<Stage>,
}

fn job(v: &Value, now: i64) -> Job {
    Job {
        id: n(v, "id"),
        url: s(v, "html_url").to_owned(),
        stage: stage(v, "started_at", "completed_at", now),
        steps: under(v, "steps")
            .iter()
            .map(|st| stage(st, "started_at", "completed_at", now))
            .collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub run: Run,
    pub jobs: Vec<Job>,
    /// Why the jobs could not be read.
    pub problem: Option<String>,
    /// The job to open from the start: the first that failed.
    pub failed_job: Option<i64>,
}

fn detail(found: &Value, jobs: Result<Value, String>, now: i64) -> Detail {
    let (jobs, problem) = match jobs {
        Ok(v) => (
            under(&v, "jobs").iter().map(|j| job(j, now)).collect(),
            None,
        ),
        Err(why) => (Vec::new(), Some(why)),
    };
    let jobs: Vec<Job> = jobs;
    let failed_job = jobs
        .iter()
        .find(|j| j.stage.conclusion == "failure")
        .map(|j| j.id);
    Detail {
        run: run(found, now),
        jobs,
        problem,
        failed_job,
    }
}

pub async fn runs(root: &str, target: Option<&str>) -> Result<Listing<Run>, String> {
    let path = path_in(target, &format!("runs?per_page={PER_PAGE}"))?;
    let found = call(root.to_owned(), path, "GET", None, false).await?;
    let (now, rows) = (time::now(), under(&found, "workflow_runs"));
    Ok(Listing {
        rows: rows.iter().map(|r| run(r, now)).collect(),
        capped: hit_cap(rows.len(), PER_PAGE),
    })
}

pub async fn read(root: &str, target: Option<&str>, id: u64) -> Result<Detail, String> {
    let (found, jobs) = futures::join!(
        call(
            root.to_owned(),
            path_in(target, &format!("runs/{id}"))?,
            "GET",
            None,
            false
        ),
        call(
            root.to_owned(),
            path_in(target, &format!("runs/{id}/jobs?per_page=100"))?,
            "GET",
            None,
            false
        ),
    );
    Ok(detail(&found?, jobs, time::now()))
}

/// The end of a job's log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Log {
    pub text: String,
    /// How many lines the whole log has.
    pub lines: usize,
    pub cut: bool,
}

fn log(text: &str) -> Log {
    let (tail, lines) = log_tail(text);
    Log {
        cut: lines > super::logs::LOG_LINES,
        text: tail,
        lines,
    }
}

pub async fn job_log(root: &str, target: Option<&str>, job: u64) -> Result<Log, String> {
    let found = call(
        root.to_owned(),
        path_in(target, &format!("jobs/{job}/logs"))?,
        "GET",
        None,
        true,
    )
    .await?;
    Ok(log(found.as_str().unwrap_or("")))
}

pub async fn change(root: &str, target: Option<&str>, id: u64, wanted: Move) -> Result<(), String> {
    let path = path_in(target, &format!("runs/{id}/{}", wanted.tail()))?;
    call(root.to_owned(), path, "POST", None, false)
        .await
        .map(drop)
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
