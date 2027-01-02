//! Tools on demand: the model is shown a small core of tools, and the rest by group, each in a few words. It opens a
//! group with `more_tools`, or by calling one of the group's tools by name, and the group stays open for as long as the
//! conversation's agent lives.
//!
//! How much is shown is the tool profile (`toolProfile`). `standard` shows the tools most work needs. `lean` is the
//! shell and little else, with a short prompt: in Microsoft's Freehand study (arXiv 2612.02442) strong models did
//! better that way at about half the cost, and weaker ones did worse, so a person chooses it and it is never guessed
//! from a model's name. `full` shows everything, as before.
//!
//! This changes only what is shown, to keep requests small. It grants and refuses nothing: every call passes the same
//! mode gate, approval and sandbox whether its group is open or not, and a call to a tool not shown still runs.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use serde_json::{Value, json};

use crate::{Tool, ToolDef, ToolResult};

/// The tool's name.
pub const NAME: &str = "more_tools";

/// How many tools the model is shown before it asks for more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Profile {
    Lean,
    #[default]
    Standard,
    Full,
}

impl Profile {
    /// The profile a setting names; anything else is the standard one.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        match text.trim() {
            "lean" => Self::Lean,
            "full" => Self::Full,
            _ => Self::Standard,
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Lean => "lean",
            Self::Standard => "standard",
            Self::Full => "full",
        }
    }
}

#[derive(Debug)]
struct Group {
    id: &'static str,
    /// What it is for, as the model reads it.
    about: &'static str,
    /// Names, or prefixes ending in `*`.
    tools: &'static [&'static str],
    /// Tools always shown whose use means the group is wanted.
    opened_by: &'static [&'static str],
}

/// What the lean profile leaves out besides [`GROUPS`]: what a shell does too, and some conveniences.
const LEAN: &[Group] = &[
    Group {
        id: FILES,
        about: "read, search and edit files with tools of their own, and ask a language server",
        tools: &[
            "read",
            "write",
            "edit",
            "ls",
            "glob",
            "grep",
            "code_search",
            "diagnostics",
            "lsp",
        ],
        opened_by: &[],
    },
    Group {
        id: "extras",
        about: "programs that call several reading tools, moving the working directory, handing files over, and a new conversation for unrelated work",
        tools: &[
            "run_code",
            "working_directory",
            "present",
            "spawn_thread",
            "job_list",
        ],
        opened_by: &[],
    },
];

const FILES: &str = "files";

/// Everything not named here is always shown, a tool nobody sorted and a connected server's included.
const GROUPS: &[Group] = &[
    Group {
        id: "terminals",
        about: "terminals that stay open, for programs that ask for input or keep running",
        tools: &["terminal_*"],
        opened_by: &[],
    },
    Group {
        id: "subagents",
        about: "collect, wait for and stop subagents, and the shared task board",
        tools: &[
            "task_output",
            "wait_tasks",
            "kill_task",
            "list_subagent_profiles",
            "comb_read",
            "open_hive",
            "team_task_*",
        ],
        opened_by: &["task"],
    },
    Group {
        id: "code",
        about: "a debugger, renames and fixes through the language server, and reading another repository",
        tools: &[
            "debug",
            "debug_run",
            "lsp_edit",
            "repo_clone",
            "repo_overview",
        ],
        opened_by: &[],
    },
    Group {
        id: "threads",
        about: "read, search and write to the person's other conversations",
        tools: &[
            "list_threads",
            "read_thread",
            "search_threads",
            "message_thread",
            "ask_thread",
        ],
        opened_by: &["spawn_thread"],
    },
    Group {
        id: "schedule",
        about: "tasks that run later or again and again, and automations started by an event",
        tools: &[
            "schedule_*",
            "create_automation",
            "list_automations",
            "delete_automation",
            "set_automation_enabled",
        ],
        opened_by: &[],
    },
    Group {
        id: "memory",
        about: "forget a memory, or put several together to answer a question",
        tools: &["forget", "reflect"],
        opened_by: &[],
    },
    Group {
        id: "computer",
        about: "see and operate the desktop's apps (the desktop_* tools)",
        tools: &["mcp__computer__*", "desktop_steps", "desktop_look"],
        opened_by: &[],
    },
    Group {
        id: "browser",
        about: "open and use web pages (the agent_browser_* tools)",
        tools: &["mcp__browser__*"],
        opened_by: &[],
    },
];

fn is_in(group: &Group, name: &str) -> bool {
    group.tools.iter().any(|tool| {
        tool.strip_suffix('*')
            .map_or(*tool == name, |prefix| name.starts_with(prefix))
    })
}

/// Which groups are open. Clones share one state, as the toolbox, its `more_tools` tool and the agent do.
#[derive(Debug, Clone, Default)]
pub struct OnDemand(Arc<Mutex<State>>);

#[derive(Debug, Default)]
struct State {
    profile: Profile,
    open: BTreeSet<&'static str>,
}

/// The groups `profile` leaves out until they are asked for.
fn groups(profile: Profile) -> impl Iterator<Item = &'static Group> {
    let (lean, usual) = match profile {
        Profile::Lean => (LEAN, GROUPS),
        Profile::Standard => (&[][..], GROUPS),
        Profile::Full => (&[][..], &[][..]),
    };
    lean.iter().chain(usual)
}

impl OnDemand {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_profile(&self, profile: Profile) {
        self.state().profile = profile;
    }

    /// Opens the group called `id`. False when there is none.
    #[must_use]
    pub fn open(&self, id: &str) -> bool {
        let mut state = self.state();
        let found = groups(state.profile).find(|group| group.id == id);
        if let Some(group) = found {
            state.open.insert(group.id);
        }
        found.is_some()
    }

    /// Notes a call: a tool's own group opens, and so does one the tool leads to. A resumed conversation's calls are
    /// noted too, so it goes on with the tools it was using.
    pub fn used(&self, name: &str, args: &Value) {
        if name == NAME {
            let _ = self.open(args["group"].as_str().unwrap_or_default());
        }
        let profile = self.state().profile;
        for group in groups(profile) {
            if is_in(group, name) || group.opened_by.contains(&name) {
                let _ = self.open(group.id);
            }
        }
    }

    /// Whether `name` is in a group that is not open yet.
    #[must_use]
    pub fn hides(&self, name: &str) -> bool {
        let state = self.state();
        groups(state.profile)
            .find(|group| is_in(group, name))
            .is_some_and(|group| !state.open.contains(group.id))
    }
}

/// What the model is shown of `all`: everything when `more_tools` is not among them (the setting is off, or it is a
/// reviewer's box), else the core, the open groups, and `more_tools` naming the groups this box has. The groups are
/// named whether open or not, so that the text stays the same and the provider's cache of it holds.
///
/// `free_shell` is Auto mode. Without it the file tools are always shown: Plan mode has no shell to read with, and where the person
/// approves each command, reading through the shell would ask them for every file.
#[must_use]
pub fn shown(state: &OnDemand, free_shell: bool, mut all: Vec<ToolDef>) -> Vec<ToolDef> {
    if !all.iter().any(|tool| tool.name == NAME) {
        return all;
    }
    let profile = state.state().profile;
    let files_too = !free_shell;
    let here: Vec<&Group> = groups(profile)
        .filter(|group| !(files_too && group.id == FILES))
        .filter(|group| all.iter().any(|tool| is_in(group, &tool.name)))
        .collect();
    let named: Vec<String> = here
        .iter()
        .map(|group| format!("{}: {}", group.id, group.about))
        .collect();
    let ids: Vec<&str> = here.iter().map(|group| group.id).collect();
    let file_tool = |name: &str| LEAN.iter().any(|g| g.id == FILES && is_in(g, name));
    all.retain(|tool| !state.hides(&tool.name) || (files_too && file_tool(&tool.name)));
    all.retain(|tool| tool.name != NAME || !ids.is_empty());
    if let Some(tool) = all.iter_mut().find(|tool| tool.name == NAME) {
        tool.description = format!("{}\n{}", tool.description, named.join("\n"));
        tool.parameters["properties"]["group"]["enum"] = json!(ids);
    }
    all
}

/// The `more_tools` tool.
#[derive(Debug)]
pub struct MoreTools(pub OnDemand);

#[async_trait]
impl Tool for MoreTools {
    fn name(&self) -> &'static str {
        NAME
    }

    fn definition(&self) -> Option<Value> {
        Some(json!({
            "name": NAME,
            "description": "Shows you more tools: you have them, but they are left out until you need them. Open a group before you say something cannot be done; its tools are there from your next step.",
            "parameters": {
                "type": "object",
                "properties": { "group": { "type": "string" } },
                "required": ["group"]
            }
        }))
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let id = args["group"].as_str().unwrap_or_default();
        if self.0.open(id) {
            ToolResult::ok(format!("The {id} tools are there from your next step."))
        } else {
            let profile = self.0.state().profile;
            let ids: Vec<&str> = groups(profile).map(|group| group.id).collect();
            ToolResult::failure(format!("No group '{id}'. Groups: {}.", ids.join(", ")))
        }
    }
}

#[cfg(test)]
#[path = "on_demand_tests.rs"]
mod tests;
