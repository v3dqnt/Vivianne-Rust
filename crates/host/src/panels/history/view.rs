//! The Timeline as an interface draws it.

use std::collections::HashMap;

use serde::Serialize;
use vivianne_runtime::edits::{Kind, Moment, Source};
use vivianne_tools::git::commits::{CommitFile, CommitStat, pr_number};
use vivianne_tools::git::worktree::WorkFile;
use vivianne_tools::git::{self, Commit};

use super::groups;
use super::timeline::{self, Entry};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct File {
    pub path: String,
    /// `A`, `D`, `M`, `R` or `U`.
    pub mark: String,
    pub added: Option<u32>,
    pub removed: Option<u32>,
    /// Within a message, a file no tool was seen to change: it may be anyone's work.
    pub found: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MomentRow {
    pub id: u64,
    pub title: String,
    pub when: String,
    /// The chat it came from, when it is known.
    pub thread: Option<String>,
    pub files: Vec<File>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitRow {
    pub hash: String,
    pub subject: String,
    pub author: String,
    pub when: String,
    pub files: Option<u32>,
    pub added: Option<u32>,
    pub removed: Option<u32>,
    pub merge: bool,
    /// The pull request its subject names.
    pub pull: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRow {
    pub number: u64,
    pub title: String,
    pub head: CommitRow,
    pub members: Vec<CommitRow>,
    /// Commits of the pull request that are older than what is listed.
    pub hidden: usize,
    pub open_by_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Row {
    Moment(MomentRow),
    Commit(CommitRow),
    Pull(PullRow),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Work {
    pub path: String,
    pub old_path: Option<String>,
    pub mark: String,
    pub staged: bool,
    pub unstaged: bool,
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

pub(super) fn moment(moment: &Moment, now_ms: u64) -> MomentRow {
    let thread = moment.origin.thread.clone();
    let files = moment
        .files
        .iter()
        .map(|file| File {
            path: file.path.clone(),
            mark: match file.kind() {
                Kind::Added => "A",
                Kind::Deleted => "D",
                Kind::Modified => "M",
            }
            .to_owned(),
            added: None,
            removed: None,
            found: thread.is_some() && file.source == Source::Run,
        })
        .collect();
    MomentRow {
        id: moment.id,
        title: timeline::title(moment),
        when: timeline::ago(moment.at_ms, now_ms),
        thread,
        files,
    }
}

pub(super) fn commit_file(file: &CommitFile) -> File {
    File {
        path: file.path.clone(),
        mark: file.status.to_string(),
        added: file.added,
        removed: file.removed,
        found: false,
    }
}

fn commit(commit: &Commit, stat: Option<&CommitStat>, now_ms: u64) -> CommitRow {
    let when = git::time::epoch(&commit.date)
        .and_then(|secs| u64::try_from(secs).ok())
        .map_or_else(String::new, |secs| timeline::ago(secs * 1000, now_ms));
    CommitRow {
        hash: commit.hash.clone(),
        subject: commit.message.clone(),
        author: commit.author.clone(),
        when,
        files: stat.map(|s| s.files),
        added: stat.map(|s| s.added),
        removed: stat.map(|s| s.removed),
        merge: commit.merge,
        pull: pr_number(&commit.message),
    }
}

/// The one list: moments and commits by time, a pull request's commits inside its row.
pub(super) fn rows(
    moments: &[Moment],
    commits: &[Commit],
    stats: &HashMap<String, CommitStat>,
    branches: &HashMap<String, Vec<String>>,
    now_ms: u64,
) -> Vec<Row> {
    let plan = groups::plan(commits, branches);
    let at: Vec<u64> = moments.iter().map(|m| m.at_ms).collect();
    let dated: Vec<Option<i64>> = commits.iter().map(|c| git::time::epoch(&c.date)).collect();
    let row = |i: usize| commit(&commits[i], stats.get(&commits[i].hash), now_ms);
    timeline::interleave(&at, &dated)
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Moment(i) => Some(Row::Moment(moment(&moments[i], now_ms))),
            Entry::Commit(i) if plan.inside.contains(&i) => None,
            Entry::Commit(i) => Some(match plan.groups.get(&i) {
                Some(group) => Row::Pull(PullRow {
                    number: group.number,
                    title: groups::title(&commits[i].message).to_owned(),
                    head: row(i),
                    members: group.members.iter().map(|&m| row(m)).collect(),
                    hidden: group.hidden,
                    open_by_default: groups::open_by_default(group),
                }),
                None => Row::Commit(row(i)),
            }),
        })
        .collect()
}

pub(super) fn work(file: &WorkFile) -> Work {
    Work {
        path: file.path.clone(),
        old_path: file.old_path.clone(),
        mark: file.status.to_string(),
        staged: file.staged,
        unstaged: file.unstaged,
        added: file.added,
        removed: file.removed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(hash: &str, message: &str, date: &str, merge: bool) -> Commit {
        Commit {
            hash: hash.to_owned(),
            author: "a".to_owned(),
            date: date.to_owned(),
            message: message.to_owned(),
            merge,
        }
    }

    #[test]
    fn a_pull_requests_commits_are_listed_inside_its_row() {
        let commits = [
            named(
                "m",
                "Merge pull request #7 from o/b",
                "2026-01-03T00:00:00Z",
                true,
            ),
            named("x", "Work", "2026-01-02T00:00:00Z", false),
            named("y", "Before", "2026-01-01T00:00:00Z", false),
        ];
        let branches = HashMap::from([("m".to_owned(), vec!["x".to_owned()])]);
        let rows = rows(&[], &commits, &HashMap::new(), &branches, 0);
        assert_eq!(rows.len(), 2);
        let Row::Pull(pull) = &rows[0] else {
            panic!("a pull request first")
        };
        assert_eq!(
            (
                pull.number,
                pull.title.as_str(),
                pull.members.len(),
                pull.open_by_default
            ),
            (7, "o/b", 1, true)
        );
    }
}
