//! The other machines as Home shows them, and what can be done on one from here: run a prompt, answer a run that
//! waits, and open, type into and close a terminal.
//!
//! A model key sent to a machine is for that connection only. It is in no type an interface reads.

use std::collections::HashSet;

use serde::Serialize;
use vivianne_remote::client::{Hub, View};
use vivianne_remote::protocol::{AgentState, ClientMessage, WireEvent};

use crate::worst;

/// A machine's threads listed before the rest are left to the search.
const THREADS_LISTED: usize = 30;
/// The latest runs shown on a machine.
const RUNS_SHOWN: usize = 2;
/// How much of a run's text is shown, from its end.
const TAIL_CHARS: usize = 1200;
const PANE_SIZE: (u16, u16) = (100, 24);
const OFFLINE: &str = "That machine is not connected.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    pub id: String,
    pub label: String,
    /// `! auth`, `! error`, or nothing.
    pub badge: String,
    pub status: String,
    /// What is shown is what it last said: dim it, and take no input.
    pub cached: bool,
    pub threads: Vec<MachineThread>,
    pub runs: Vec<MachineRun>,
    pub panes: Vec<MachinePane>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MachineThread {
    pub id: String,
    pub title: String,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Waiting {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineRun {
    pub thread_id: String,
    /// The end of what it has said.
    pub text: String,
    /// What it is waiting for the person to allow. Never offered from a cached view.
    pub waiting: Option<Waiting>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MachinePane {
    pub id: String,
    pub agent: String,
    pub state: String,
    /// The screen as text; empty until one has been sent.
    pub screen: String,
}

fn run_of(view: &View, thread_id: &str) -> MachineRun {
    let mut text = String::new();
    let mut waiting = None;
    for (_, event) in view.activity.iter().filter(|(id, _)| id == thread_id) {
        match event {
            WireEvent::Text { text: piece } => text.push_str(piece),
            WireEvent::Approval { id, title } => {
                waiting = Some(Waiting {
                    id: id.clone(),
                    title: title.clone(),
                })
            }
            WireEvent::ToolStart { name, summary } => {
                text.push_str(&format!("\n[{name}] {summary}\n"));
                waiting = None;
            }
            WireEvent::Done | WireEvent::Stopped | WireEvent::Failed { .. } => waiting = None,
            _ => {}
        }
    }
    let skip = text.chars().count().saturating_sub(TAIL_CHARS);
    MachineRun {
        thread_id: thread_id.to_owned(),
        text: text.chars().skip(skip).collect(),
        waiting: waiting.filter(|_| !view.is_cached()),
    }
}

/// One machine as a page draws it.
#[must_use]
pub fn shown(view: &View) -> Machine {
    let cached = view.is_cached();
    let threads = view
        .threads
        .iter()
        .take(THREADS_LISTED)
        .map(|thread| {
            let state = view
                .runs
                .iter()
                .find(|run| run.thread_id == thread.id)
                .map_or("Saved", |run| match run.state {
                    AgentState::Working => "Working",
                    AgentState::Blocked => "Waiting for you",
                    AgentState::Idle | AgentState::Unknown => "Idle",
                });
            let state = if cached {
                format!("{state} · last seen")
            } else {
                state.to_owned()
            };
            MachineThread {
                id: thread.id.clone(),
                title: thread.title.clone(),
                state,
            }
        })
        .collect();
    let mut seen = HashSet::new();
    let runs = view
        .activity
        .iter()
        .rev()
        .filter(|(id, _)| seen.insert(id.as_str()))
        .take(RUNS_SHOWN)
        .map(|(id, _)| run_of(view, id))
        .collect();
    let panes = view
        .panes
        .iter()
        .map(|pane| MachinePane {
            id: pane.id.clone(),
            agent: pane.agent.clone().unwrap_or_default(),
            state: match pane.state {
                AgentState::Working => "working",
                AgentState::Blocked => "waiting for you",
                AgentState::Idle => "idle",
                AgentState::Unknown => "",
            }
            .to_owned(),
            screen: view
                .frames
                .get(&pane.id)
                .map(|(lines, _)| lines.join("\n"))
                .unwrap_or_default(),
        })
        .collect();
    Machine {
        id: view.machine.id.clone(),
        label: view.machine.label.clone(),
        badge: view.badge().to_owned(),
        status: view.status_text(),
        cached,
        threads,
        runs,
        panes,
    }
}

/// The saved machines as they are now.
#[must_use]
pub fn list() -> Vec<Machine> {
    let mut views = Hub::global().views();
    if worst::enabled() {
        views = worst::machines(views);
    }
    views.iter().map(shown).collect()
}

/// Whether the machines are on screen. Only then do they stream run output and terminal screens.
pub fn set_on_screen(on: bool) {
    Hub::global().set_all_in_view(on);
}

fn send(machine: &str, message: ClientMessage) -> Result<(), String> {
    if Hub::global().send(machine, message) {
        Ok(())
    } else {
        Err(OFFLINE.to_owned())
    }
}

/// An id that is not guessable by chance and does not repeat, for a thread or a pane. Not a secret.
fn fresh_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// What running a prompt on a machine sends: the model key for this connection, when there is one, then the run.
fn run_messages(
    selection: (String, String),
    key: Option<String>,
    thread_id: &str,
    workspace: &str,
    prompt: &str,
) -> Vec<ClientMessage> {
    let (provider, model) = selection;
    let credential = key.map(|key| ClientMessage::SessionCredential {
        provider: provider.clone(),
        key,
    });
    let run = ClientMessage::RunPrompt {
        thread_id: thread_id.to_owned(),
        workspace: workspace.trim().to_owned(),
        prompt: prompt.trim().to_owned(),
        provider,
        model,
        mode: "ask".to_owned(),
    };
    credential.into_iter().chain([run]).collect()
}

/// Starts a prompt on a machine, in a new thread there. The thread's id.
///
/// # Errors
/// An empty prompt, no model chosen, or a machine that is not connected.
pub fn run_prompt(machine: &str, workspace: &str, prompt: &str) -> Result<String, String> {
    if prompt.trim().is_empty() {
        return Err("Write what to ask first.".to_owned());
    }
    let selection = vivianne_providers::env::selection()?;
    let key = vivianne_providers::env::key_for(&selection.provider);
    let thread = fresh_id();
    for message in run_messages(
        (selection.provider, selection.model),
        key,
        &thread,
        workspace,
        prompt,
    ) {
        send(machine, message)?;
    }
    Ok(thread)
}

/// The person's answer to a run that waits on a machine.
///
/// # Errors
/// When the machine is not connected.
pub fn answer(machine: &str, thread_id: &str, id: &str, allow: bool) -> Result<(), String> {
    send(
        machine,
        ClientMessage::ApprovalAnswer {
            thread_id: thread_id.to_owned(),
            id: id.to_owned(),
            allow,
        },
    )
}

fn open_message(pane: &str, workspace: &str, command: &str) -> ClientMessage {
    let command = command.trim();
    ClientMessage::PaneOpen {
        pane: pane.to_owned(),
        workspace: workspace.trim().to_owned(),
        command: (!command.is_empty()).then(|| command.to_owned()),
        cols: PANE_SIZE.0,
        rows: PANE_SIZE.1,
    }
}

/// Opens a terminal on a machine, running `command` if one is given. The pane's id.
///
/// # Errors
/// When the machine is not connected.
pub fn open_pane(machine: &str, workspace: &str, command: &str) -> Result<String, String> {
    let pane = format!("p{}", fresh_id());
    send(machine, open_message(&pane, workspace, command))?;
    Ok(pane)
}

/// Types a line into a terminal on a machine, and Enter.
///
/// # Errors
/// When the machine is not connected.
pub fn type_into(machine: &str, pane: &str, line: &str) -> Result<(), String> {
    send(
        machine,
        ClientMessage::PaneInput {
            pane: pane.to_owned(),
            data: format!("{line}\r"),
        },
    )
}

/// # Errors
/// When the machine is not connected.
pub fn close_pane(machine: &str, pane: &str) -> Result<(), String> {
    send(
        machine,
        ClientMessage::PaneClose {
            pane: pane.to_owned(),
        },
    )
}

#[cfg(test)]
#[path = "machines_tests.rs"]
mod tests;
