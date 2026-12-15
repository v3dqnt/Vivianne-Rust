//! What a conversation has going on beside the chat: background jobs, subagents and the task board, and the person's
//! own stop button for the first two. Screens only draw this (R1.4).

use crate::Agent;
use crate::orchestration::{Registry, Status, team};

/// Characters of a job's output shown, counted from the end.
const OUTPUT_CHARS: usize = 8_000;
/// Finished subagents listed after the working ones.
const FINISHED_SHOWN: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobLine {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub stopping: bool,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubagentLine {
    pub id: String,
    pub name: String,
    pub description: String,
    pub running: bool,
    /// `running`, `completed`, `failed: …` or `stopped`.
    pub state: String,
    pub tool_calls: u32,
    pub seconds: u64,
    /// It leads a squad in a hive.
    pub foreman: bool,
    /// The foreman whose squad it works in, by id.
    pub squad: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskLine {
    pub id: String,
    pub subject: String,
    pub state: &'static str,
    pub owner: Option<String>,
    pub warning: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Activity {
    /// Jobs that have not ended, oldest first.
    pub jobs: Vec<JobLine>,
    /// Working subagents, then the latest finished ones.
    pub subagents: Vec<SubagentLine>,
    /// The task board; empty unless the `team` setting is on and a task exists.
    pub tasks: Vec<TaskLine>,
    /// Why the board could not be read.
    pub board_problem: Option<String>,
}

fn task_state(view: &team::View) -> &'static str {
    match view.status {
        team::Status::Pending if view.ready => "ready",
        team::Status::Pending => "blocked",
        team::Status::InProgress => "in progress",
        team::Status::Completed => "done",
        team::Status::Deleted => "deleted",
    }
}

fn lines(board: &team::Board) -> Vec<TaskLine> {
    board
        .list()
        .into_iter()
        .map(|(view, _)| TaskLine {
            state: task_state(&view),
            id: view.id,
            subject: view.subject,
            owner: view.owner,
            warning: !view.write_scope_warnings.is_empty(),
        })
        .collect()
}

fn subagents(thread: &str) -> Vec<SubagentLine> {
    let line = |handle: &crate::orchestration::Handle| {
        let status = handle.status();
        let (tool_calls, seconds) = handle.progress();
        SubagentLine {
            id: handle.id.clone(),
            name: handle.name.clone(),
            description: handle.description.clone(),
            running: !status.is_done(),
            state: match status {
                Status::Running if handle.waiting() => "waiting its turn".to_owned(),
                Status::Running => "running".to_owned(),
                Status::Completed(_) => "completed".to_owned(),
                Status::Failed(why) => format!("failed: {why}"),
                Status::Cancelled(_) => "stopped".to_owned(),
            },
            tool_calls,
            seconds,
            foreman: crate::orchestration::hive::is_foreman(&handle.id),
            squad: crate::orchestration::hive::squad_of(&handle.id),
        }
    };
    let all: Vec<SubagentLine> = Registry::global()
        .of(thread)
        .iter()
        .map(|h| line(h))
        .collect();
    let (running, done): (Vec<_>, Vec<_>) = all.into_iter().partition(|s| s.running);
    let recent = done.into_iter().rev().take(FINISHED_SHOWN);
    running.into_iter().chain(recent).collect()
}

impl Agent {
    /// What this agent's conversation has going on now.
    #[must_use]
    pub fn activity(&self) -> Activity {
        let now = crate::automation::now_ms();
        let mut activity = Activity {
            jobs: self
                .background_jobs()
                .into_iter()
                .map(|job| JobLine {
                    id: job.id,
                    label: job.label,
                    kind: job.kind,
                    stopping: job.status == vivianne_tools::jobs::JobStatus::Stopping,
                    // Whole seconds, so an unchanged list compares equal within one.
                    seconds: now.saturating_sub(job.started_at) / 1000,
                })
                .collect(),
            ..Activity::default()
        };
        let Some(thread) = self.thread_name() else {
            return activity;
        };
        activity.subagents = subagents(&thread);
        if self.has_tool("team_task_list") {
            match team::Store::standard().read(&thread) {
                Ok(board) => activity.tasks = lines(&board),
                Err(why) => activity.board_problem = Some(why.to_string()),
            }
        }
        activity
    }

    /// The end of what a job has printed, without moving what the agent has read.
    pub fn job_output(&self, id: &str) -> Result<String, String> {
        let read = self
            .jobs()
            .registry()
            .read_at(id, 0, None)
            .map_err(|e| e.to_string())?;
        let text: String = read.chunks.iter().map(|c| c.text.as_str()).collect();
        let skip = text.chars().count().saturating_sub(OUTPUT_CHARS);
        Ok(text.chars().skip(skip).collect())
    }

    /// The person stops a job. The agent is still told it ended: this was not its own doing.
    pub fn stop_job(&self, id: &str) -> Result<(), String> {
        self.jobs()
            .registry()
            .kill(id, None, Some("stopped by the user"))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// The person stops one of this conversation's subagents.
    pub fn stop_subagent(&self, id: &str) -> Result<(), String> {
        let handle = self
            .thread_name()
            .and_then(|thread| Registry::global().get(&thread, id))
            .ok_or_else(|| "that subagent is not here any more".to_owned())?;
        if handle.kill(Some("stopped by the user".to_owned())) {
            Ok(())
        } else {
            Err("it had already finished".to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use async_trait::async_trait;
    use serde_json::json;
    use vivianne_providers::{ChatRequest, EventStream, Provider, ProviderError};
    use vivianne_tools::Toolbox;

    use super::*;

    struct Silent;

    #[async_trait]
    impl Provider for Silent {
        fn id(&self) -> &'static str {
            "silent"
        }

        async fn stream(&self, _request: &ChatRequest) -> Result<EventStream, ProviderError> {
            Err(ProviderError::Failed("not asked in this test".to_owned()))
        }
    }

    #[tokio::test]
    async fn a_job_the_person_stops_is_listed_until_then_and_the_agent_is_told() {
        let tools = Toolbox::coding(&std::env::temp_dir());
        let command = if cfg!(windows) {
            "echo started; Start-Sleep -Seconds 60"
        } else {
            "echo started; sleep 60"
        };
        let out = tools
            .execute(
                "shell",
                &json!({ "command": command, "run_in_background": true }),
            )
            .await
            .expect("shell");
        assert!(!out.is_error, "{}", out.content);
        let agent = crate::Agent::new(Arc::new(Silent), "m", None, tools);
        let listed = agent.activity().jobs;
        assert_eq!(listed.len(), 1, "{listed:?}");
        let id = listed[0].id.clone();
        for _ in 0..100 {
            if agent.job_output(&id).expect("known").contains("started") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(agent.job_output(&id).expect("known").contains("started"));
        agent.stop_job(&id).expect("stopped");
        // Not waited on: a waiter would count as someone who already knows, and no notice would follow.
        for _ in 0..100 {
            if agent.has_steering() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(agent.activity().jobs.is_empty());
        let told = agent.take_waiting().expect("the agent hears of it");
        assert!(told.contains("stopped by the user"), "{told}");
        assert!(agent.stop_job("bash-none").is_err());
        assert!(agent.stop_subagent("agent-1").is_err());
    }

    #[test]
    fn a_task_reads_as_ready_blocked_in_progress_or_done() {
        let mut board = team::Board::default();
        for (subject, blocked) in [("a", vec![]), ("b", vec!["task-1".to_owned()])] {
            board
                .create(&team::Create {
                    subject: subject.to_owned(),
                    description: "d".to_owned(),
                    blocked_by: blocked,
                    write_scopes: Vec::new(),
                })
                .expect("created");
        }
        let states: Vec<&str> = lines(&board).iter().map(|l| l.state).collect();
        assert_eq!(states, ["ready", "blocked"]);
    }
}
