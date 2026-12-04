//! The dock's activity: background jobs with their output and a stop button, subagents with theirs, and the task
//! board. It draws `vivianne_runtime::activity` and nothing else.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, SharedString, div, px};
use vivianne_runtime::Agent;
use vivianne_runtime::activity::{Activity, JobLine, SubagentLine, TaskLine};

use super::dock::{Dock, section_with};
use super::muted;
use crate::theme::{self, color};

/// How often the list and its clocks are read again.
const REFRESH: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct State {
    agent: Option<Arc<Agent>>,
    activity: Activity,
    /// The job whose output is open, with that output.
    open: Option<(String, String)>,
    /// The id whose stop was asked once and waits for the second click.
    confirming: Option<String>,
    /// Why the last stop or read did not happen.
    problem: Option<String>,
    watching: bool,
}

/// `75` as `1m 15s`.
fn elapsed(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, s) => format!("{s}s"),
        (0, m, s) => format!("{m}m {s}s"),
        (h, m, _) => format!("{h}h {m}m"),
    }
}

/// A command may be many lines; its first says which it is.
fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().to_owned()
}

impl Dock {
    /// How many jobs and subagents are working now.
    pub(super) fn running(&self) -> usize {
        let now = &self.activity.activity;
        now.jobs.len() + now.subagents.iter().filter(|a| a.running).count()
    }

    /// Follows the active chat's agent; `None` for a coding agent, which keeps its own.
    pub fn set_agent(&mut self, agent: Option<Arc<Agent>>, cx: &mut Context<Self>) {
        let same = match (&self.activity.agent, &agent) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.activity = State {
                agent,
                watching: self.activity.watching,
                ..State::default()
            };
            self.read_activity(cx);
        }
        if !self.activity.watching {
            self.activity.watching = true;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(REFRESH).await;
                    if !vivianne_ui_base::perf::window_active() {
                        continue;
                    }
                    if this.update(cx, |dock, cx| dock.read_activity(cx)).is_err() {
                        return;
                    }
                }
            })
            .detach();
        }
    }

    /// Reads the activity again, and redraws only when something changed.
    fn read_activity(&mut self, cx: &mut Context<Self>) {
        let state = &mut self.activity;
        let now = state
            .agent
            .as_ref()
            .map(|agent| agent.activity())
            .unwrap_or_default();
        // The open output follows the job; once the job is gone the last of it stays.
        let output = state.open.as_ref().and_then(|(id, shown)| {
            let fresh = state.agent.as_ref()?.job_output(id).ok()?;
            (fresh != *shown).then_some((id.clone(), fresh))
        });
        let changed = now != state.activity || output.is_some();
        state.activity = now;
        if let Some(output) = output {
            state.open = Some(output);
        }
        if changed {
            cx.notify();
        }
    }

    fn toggle_output(&mut self, id: &str, cx: &mut Context<Self>) {
        let state = &mut self.activity;
        state.problem = None;
        if state.open.as_ref().is_some_and(|(open, _)| open == id) {
            state.open = None;
        } else if let Some(agent) = &state.agent {
            match agent.job_output(id) {
                Ok(text) => state.open = Some((id.to_owned(), text)),
                Err(why) => state.problem = Some(why),
            }
        }
        cx.notify();
    }

    /// The first click asks, the second stops.
    fn stop(&mut self, id: &str, subagent: bool, cx: &mut Context<Self>) {
        let state = &mut self.activity;
        state.problem = None;
        if state.confirming.as_deref() != Some(id) {
            state.confirming = Some(id.to_owned());
            cx.notify();
            return;
        }
        state.confirming = None;
        if let Some(agent) = &state.agent {
            let stopped = if subagent {
                agent.stop_subagent(id)
            } else {
                agent.stop_job(id)
            };
            state.problem = stopped.err();
        }
        self.read_activity(cx);
        cx.notify();
    }

    fn stop_button(&self, id: &str, subagent: bool, cx: &mut Context<Self>) -> AnyElement {
        let asked = self.activity.confirming.as_deref() == Some(id);
        let key = id.to_owned();
        let button = Button::new(SharedString::from(format!("stop-{id}")))
            .xsmall()
            .label(if asked { "Confirm stop" } else { "Stop" })
            .on_click(cx.listener(move |dock, _e, _w, cx| dock.stop(&key, subagent, cx)));
        if asked {
            button.danger().into_any_element()
        } else {
            button.ghost().into_any_element()
        }
    }

    fn job_row(&self, job: &JobLine, cx: &mut Context<Self>) -> AnyElement {
        let open = self
            .activity
            .open
            .as_ref()
            .filter(|(id, _)| *id == job.id)
            .map(|(_, text)| text.clone());
        let id = job.id.clone();
        let show = Button::new(SharedString::from(format!("output-{}", job.id)))
            .ghost()
            .xsmall()
            .label(if open.is_some() { "Hide" } else { "Output" })
            .on_click(cx.listener(move |dock, _e, _w, cx| dock.toggle_output(&id, cx)));
        let state = if job.stopping { "stopping" } else { "running" };
        let actions = div()
            .flex()
            .gap(px(4.0))
            .child(show)
            .when(!job.stopping, |row| {
                row.child(self.stop_button(&job.id, false, cx))
            });
        let under = format!("{} · {state} · {}", job.kind, elapsed(job.seconds));
        row(first_line(&job.label), true, under, actions)
            .children(open.map(|text| {
                let text = if text.is_empty() {
                    "(no output yet)".to_owned()
                } else {
                    text
                };
                div()
                    .id(SharedString::from(format!("text-{}", job.id)))
                    .max_h(px(180.0))
                    .overflow_y_scroll()
                    .font_family(theme::MONO)
                    .text_size(theme::rem(theme::TEXT_XS))
                    .text_color(color(theme::palette().ink_muted))
                    .child(text)
            }))
            .into_any_element()
    }

    fn subagent_row(&self, agent: &SubagentLine, cx: &mut Context<Self>) -> AnyElement {
        let under = format!(
            "{} · {} tool calls · {}",
            agent.state,
            agent.tool_calls,
            elapsed(agent.seconds)
        );
        let actions = div().when(agent.running, |a| {
            a.child(self.stop_button(&agent.id, true, cx))
        });
        row(
            format!("{}: {}", agent.name, first_line(&agent.description)),
            false,
            under,
            actions,
        )
        .into_any_element()
    }

    /// The sections that have something to show.
    pub(super) fn activity_sections(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let activity = self.activity.activity.clone();
        let mut sections = Vec::new();
        if !activity.jobs.is_empty() {
            let rows: Vec<_> = activity.jobs.iter().map(|j| self.job_row(j, cx)).collect();
            sections.push(section_with("Background jobs", None, rows).into_any_element());
        }
        if !activity.subagents.is_empty() {
            let rows: Vec<_> = activity
                .subagents
                .iter()
                .map(|a| self.subagent_row(a, cx))
                .collect();
            sections.push(section_with("Subagents", None, rows).into_any_element());
        }
        if !activity.tasks.is_empty() {
            let rows: Vec<_> = activity.tasks.iter().map(task_row).collect();
            sections.push(section_with("Task board", None, rows).into_any_element());
        }
        let problem = self.activity.problem.clone().or(activity.board_problem);
        sections.extend(problem.map(|why| {
            div()
                .text_color(color(theme::palette().danger))
                .child(why)
                .into_any_element()
        }));
        sections
    }
}

/// A title with its actions on one line, and a muted line under it.
fn row(title: String, mono: bool, under: String, actions: Div) -> Div {
    let title = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_color(color(theme::palette().ink))
        .when(mono, |t| {
            t.font_family(theme::MONO).text_size(theme::rem(theme::TEXT_SM))
        })
        .child(title);
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(title)
                .child(actions),
        )
        .child(muted(under).text_size(theme::rem(theme::TEXT_XS)))
}

fn task_row(task: &TaskLine) -> AnyElement {
    let mut under = format!("{} · {}", task.id, task.state);
    if let Some(owner) = &task.owner {
        under.push_str(&format!(" · {owner}"));
    }
    if task.warning {
        under.push_str(" · overlaps another task's files");
    }
    row(task.subject.clone(), false, under, div()).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::elapsed;

    #[test]
    fn the_time_reads_in_the_two_largest_units() {
        assert_eq!(elapsed(5), "5s");
        assert_eq!(elapsed(75), "1m 15s");
        assert_eq!(elapsed(3 * 3600 + 120), "3h 2m");
    }
}
