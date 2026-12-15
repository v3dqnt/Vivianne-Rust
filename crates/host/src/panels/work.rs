//! The conversation's background work (jobs, subagents, the task board) and what the newest run changed, as the part
//! above the message box says it.

use serde::Serialize;
use vivianne_runtime::activity::{Activity, JobLine, SubagentLine, TaskLine};
use vivianne_runtime::changes::ChangesSummary;
use vivianne_runtime::checkpoints::LastRun;

use crate::text::plural;

/// The most files of a run listed before the rest are only counted.
pub const FILES_SHOWN: usize = 12;

/// `75` as `1m 15s`.
#[must_use]
pub fn elapsed(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, s) => format!("{s}s"),
        (0, m, s) => format!("{m}m {s}s"),
        (h, m, _) => format!("{h}h {m}m"),
    }
}

/// A command may be many lines; its first says which it is.
#[must_use]
pub fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().to_owned()
}

/// How many jobs and subagents are working now.
#[must_use]
pub fn running(now: &Activity) -> usize {
    now.jobs.len() + now.subagents.iter().filter(|a| a.running).count()
}

#[must_use]
pub fn job_under(job: &JobLine) -> String {
    let state = if job.stopping { "stopping" } else { "running" };
    format!(
        "{} \u{b7} {state} \u{b7} {}",
        job.kind,
        elapsed(job.seconds)
    )
}

#[must_use]
pub fn subagent_title(agent: &SubagentLine) -> String {
    format!("{}: {}", agent.name, first_line(&agent.description))
}

#[must_use]
pub fn subagent_under(agent: &SubagentLine) -> String {
    format!(
        "{} \u{b7} {} tool calls \u{b7} {}",
        agent.state,
        agent.tool_calls,
        elapsed(agent.seconds)
    )
}

#[must_use]
pub fn task_under(task: &TaskLine) -> String {
    let mut under = format!("{} \u{b7} {}", task.id, task.state);
    if let Some(owner) = &task.owner {
        under.push_str(&format!(" \u{b7} {owner}"));
    }
    if task.warning {
        under.push_str(" \u{b7} overlaps another task's files");
    }
    under
}

/// The title over the newest run's files, as the recorder saw it.
#[must_use]
pub fn summary_title(summary: &ChangesSummary) -> String {
    format!(
        "Last run \u{b7} {} \u{b7} +{} \u{2212}{}",
        plural(summary.total as u64, "file", "files"),
        summary.added,
        summary.deleted
    )
}

/// The same when only the checkpoints saw it.
#[must_use]
pub fn run_title(run: &LastRun) -> String {
    format!(
        "Last run \u{b7} {}",
        plural(run.files.len() as u64, "file", "files")
    )
}

/// The words on the closed card.
#[must_use]
pub fn said(running: usize, changed: usize) -> String {
    let mut said = Vec::new();
    if running > 0 {
        said.push(format!("{running} running"));
    }
    if changed > 0 {
        said.push(format!(
            "Last run changed {}",
            plural(changed as u64, "file", "files")
        ));
    }
    if said.is_empty() {
        said.push("Background work".to_owned());
    }
    said.join(" \u{b7} ")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct File {
    pub path: String,
    /// `A`, `D` or `M`, when only the checkpoints saw the run.
    pub mark: Option<String>,
    pub added: Option<usize>,
    pub removed: Option<usize>,
    /// `binary` or `large`, when there are no counts to give.
    pub note: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    pub title: String,
    pub files: Vec<File>,
    /// Files not listed.
    pub more: usize,
    pub total: usize,
    /// Only while the checkpoints can put it back.
    pub undoable: bool,
}

/// The newest run's files, or nothing when it changed none. The recorder's list is preferred: it has line counts and
/// covers edits git does not see.
#[must_use]
pub fn last_run(run: Option<&LastRun>, summary: Option<&ChangesSummary>) -> Option<Run> {
    let undoable = run.is_some_and(|run| !run.files.is_empty());
    if let Some(summary) = summary.filter(|s| s.total > 0) {
        let files: Vec<File> = summary
            .files
            .iter()
            .take(FILES_SHOWN)
            .map(|file| {
                let note = if file.binary {
                    Some("binary")
                } else {
                    file.oversized.then_some("large")
                };
                File {
                    path: file.display.clone(),
                    mark: None,
                    added: note.is_none().then_some(file.added),
                    removed: note.is_none().then_some(file.deleted),
                    note,
                }
            })
            .collect();
        let more = summary.total.saturating_sub(files.len());
        return Some(Run {
            title: summary_title(summary),
            files,
            more,
            total: summary.total,
            undoable,
        });
    }
    let run = run.filter(|run| !run.files.is_empty())?;
    let files: Vec<File> = run
        .files
        .iter()
        .take(FILES_SHOWN)
        .map(|(path, mark)| File {
            path: path.clone(),
            mark: Some(mark.to_string()),
            added: None,
            removed: None,
            note: None,
        })
        .collect();
    let more = run.files.len().saturating_sub(files.len());
    Some(Run {
        title: run_title(run),
        files,
        more,
        total: run.files.len(),
        undoable,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub id: String,
    pub title: String,
    pub under: String,
    pub stoppable: bool,
    /// For a subagent in a hive: it leads a squad.
    pub foreman: bool,
    /// For a subagent in a hive: the foreman whose squad it is in, by id.
    pub squad: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Work {
    pub said: String,
    pub jobs: Vec<Line>,
    pub subagents: Vec<Line>,
    pub tasks: Vec<Line>,
    /// Why the task board could not be read.
    pub problem: Option<String>,
    pub last_run: Option<Run>,
}

/// What to draw above the message box; nothing while there is neither work nor a change.
#[must_use]
pub fn work(
    now: &Activity,
    run: Option<&LastRun>,
    summary: Option<&ChangesSummary>,
) -> Option<Work> {
    let last_run = last_run(run, summary);
    let idle = now.jobs.is_empty()
        && now.subagents.is_empty()
        && now.tasks.is_empty()
        && now.board_problem.is_none();
    if idle && last_run.is_none() {
        return None;
    }
    Some(Work {
        said: said(running(now), last_run.as_ref().map_or(0, |r| r.total)),
        jobs: now
            .jobs
            .iter()
            .map(|job| Line {
                id: job.id.clone(),
                title: first_line(&job.label),
                under: job_under(job),
                stoppable: !job.stopping,
                foreman: false,
                squad: None,
            })
            .collect(),
        subagents: now
            .subagents
            .iter()
            .map(|a| Line {
                id: a.id.clone(),
                title: subagent_title(a),
                under: subagent_under(a),
                stoppable: a.running,
                foreman: a.foreman,
                squad: a.squad.clone(),
            })
            .collect(),
        tasks: now
            .tasks
            .iter()
            .map(|t| Line {
                id: t.id.clone(),
                title: t.subject.clone(),
                under: task_under(t),
                stoppable: false,
                foreman: false,
                squad: None,
            })
            .collect(),
        problem: now.board_problem.clone(),
        last_run,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_reads_in_the_two_largest_units() {
        assert_eq!(elapsed(5), "5s");
        assert_eq!(elapsed(75), "1m 15s");
        assert_eq!(elapsed(3 * 3600 + 120), "3h 2m");
    }

    #[test]
    fn nothing_is_drawn_while_nothing_runs_and_nothing_changed() {
        assert_eq!(work(&Activity::default(), None, None), None);
    }

    #[test]
    fn a_run_the_checkpoints_saw_lists_its_files_and_can_be_undone() {
        let run = LastRun {
            before: 1,
            files: (0..14).map(|i| (format!("f{i}"), 'M')).collect(),
        };
        let shown = work(&Activity::default(), Some(&run), None).expect("a card");
        assert_eq!(shown.said, "Last run changed 14 files");
        let last = shown.last_run.expect("a run");
        assert_eq!((last.files.len(), last.more, last.undoable), (12, 2, true));
    }
}
