//! The hive: how one conversation runs hundreds of subagents. The conversation's own agent (the queen) starts
//! foremen; each foreman owns one area and runs a squad of at most [`SQUAD`] workers, then answers with one digest.
//! Workers past the live limit wait their turn ([`super::subagents`]); foremen don't take a slot, since they mostly
//! wait on their squads. Whole answers stay in the comb, so a digest never loses what a worker found.
//!
//! The hive is not how ordinary parallel work runs: that is plain subagents through the task tool. A hive exists only
//! once the queen opens one with [`OpenHive`], with a plan of at least [`MIN_AREAS`] areas and [`MIN_TASKS`] worker tasks
//! in all, and the person approves it (the tool is on no allow list, so it always asks). Until then no foreman can start.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_tools::{Tool, ToolResult};

use super::subagents::Handle;
use super::{Caller, caller};

/// The most workers one foreman has going or waiting at once.
pub const SQUAD: usize = 16;
/// The most foremen one conversation has going at once.
pub const FOREMEN: usize = 16;

/// A hive needs at least this many separate areas: fewer is a job for plain subagents.
pub const MIN_AREAS: usize = 3;
/// And at least this many worker tasks across them: more than plain subagents can run in a few rounds.
pub const MIN_TASKS: usize = 40;
/// The most tasks one area may claim: a squad of 16, eight rounds over.
const MOST_PER_AREA: usize = SQUAD * 8;

/// An open hive: what it is for, and the areas its foremen own.
struct Hive {
    goal: String,
    areas: Vec<String>,
}

static HIVES: LazyLock<Mutex<HashMap<String, Hive>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn hives() -> std::sync::MutexGuard<'static, HashMap<String, Hive>> {
    HIVES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens a hive in `thread` for `goal`, split into `areas` of (name, estimated worker tasks).
///
/// # Errors
/// The plan is too small for a hive, or too vague, in words for the model.
pub fn open(thread: &str, goal: &str, areas: &[(String, usize)]) -> Result<String, String> {
    if goal.trim().len() < 20 {
        return Err("say what the whole job is in a sentence or more.".to_owned());
    }
    if areas.len() < MIN_AREAS || areas.len() > FOREMEN {
        return Err(format!(
            "a hive has {MIN_AREAS} to {FOREMEN} areas; this plan has {}. For fewer, start plain subagents with the task tool.",
            areas.len()
        ));
    }
    if let Some((name, n)) = areas.iter().find(|(_, n)| *n == 0 || *n > MOST_PER_AREA) {
        return Err(format!(
            "area '{name}' claims {n} tasks; each area has 1 to {MOST_PER_AREA}."
        ));
    }
    let total: usize = areas.iter().map(|(_, n)| n).sum();
    if total < MIN_TASKS {
        return Err(format!(
            "{total} tasks is not a hive's worth (it takes {MIN_TASKS} or more). Use plain subagents with the task tool."
        ));
    }
    hives().insert(
        thread.to_owned(),
        Hive {
            goal: goal.trim().to_owned(),
            areas: areas.iter().map(|(a, _)| a.trim().to_owned()).collect(),
        },
    );
    Ok(format!(
        "The hive is open: {} areas, about {total} tasks. Start one foreman per area with the task tool (role foreman, the area as its description).",
        areas.len()
    ))
}

/// Whether `thread` has an open hive.
#[must_use]
pub fn is_open(thread: &str) -> bool {
    hives().contains_key(thread)
}

const FOREMAN_BRIEF: &str = "You are a foreman in a hive. You own one area of a bigger job. Split it into small, separate \
tasks and hand each to a worker with the task tool (at most 16 at once; more wait their turn). Give each worker the files \
it may change, so no two edit the same file. Collect answers with wait_tasks; read a long one in full with comb_read. \
Settle conflicts between workers yourself. Answer with one digest: what was done, how each part was checked, and what \
is still open or unproven.";

#[allow(dead_code)]
struct Squad {
    thread: String,
    area: String,
    name: String,
    members: Vec<Arc<Handle>>,
}

static SQUADS: LazyLock<Mutex<HashMap<String, Squad>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn squads() -> std::sync::MutexGuard<'static, HashMap<String, Squad>> {
    SQUADS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The foreman `caller` is, if it is one.
fn foreman_of(caller: &Caller) -> Option<String> {
    let id = &caller.member.as_ref()?.id;
    squads().contains_key(id).then(|| id.clone())
}

/// Whether `caller` may start a subagent in `role` ("worker" or "foreman").
///
/// # Errors
/// Why not, in words for the model.
pub fn may_start(caller: &Caller, role: &str) -> Result<(), String> {
    if !matches!(role, "worker" | "foreman") {
        return Err(format!("'{role}' is not a role: use worker or foreman."));
    }
    if caller.depth == 0 {
        if role == "foreman" {
            if !is_open(&caller.thread) {
                return Err("foremen work only in an open hive, which is for very large jobs: open one with open_hive, or use plain workers.".to_owned());
            }
            let going = going_foremen(&caller.thread);
            if going >= FOREMEN {
                return Err(format!(
                    "{FOREMEN} foremen are already working; wait for one to finish."
                ));
            }
        }
        return Ok(());
    }
    let Some(id) = foreman_of(caller) else {
        return Err("you are a subagent already: do the work yourself.".to_owned());
    };
    if role == "foreman" {
        return Err("a foreman starts workers, not more foremen.".to_owned());
    }
    let busy = squads()
        .get(&id)
        .map_or(0, |s| s.members.iter().filter(|h| !h.is_done()).count());
    if busy >= SQUAD {
        return Err(format!(
            "your squad already has {SQUAD} workers going; collect some with wait_tasks first."
        ));
    }
    Ok(())
}

fn going_foremen(thread: &str) -> usize {
    super::Registry::global()
        .of(thread)
        .iter()
        .filter(|h| !h.is_done() && squads().contains_key(&h.id))
        .count()
}

/// The prompt a new subagent starts from: a foreman is told how to lead; a foreman's worker is told whose squad it is
/// in and what the squad's area is, so it keeps to it.
#[must_use]
pub fn brief(caller: &Caller, foreman: bool, _description: &str, prompt: &str) -> String {
    if foreman {
        let goal = hives()
            .get(&caller.thread)
            .map(|h| h.goal.clone())
            .unwrap_or_default();
        return format!("{FOREMAN_BRIEF}\n\nThe whole job: {goal}\n\nYour area:\n{prompt}");
    }
    let Some(id) = foreman_of(caller) else {
        return prompt.to_owned();
    };
    let Some((name, area)) = squads().get(&id).map(|s| (s.name.clone(), s.area.clone())) else {
        return prompt.to_owned();
    };
    let area: String = area.chars().take(2_000).collect();
    format!(
        "You are a worker in {name}'s squad. The squad's area: {area}\nKeep to your task and change only the files it names. \
End with what you did, how you checked it, and what is still open.\n\nYour task:\n{prompt}"
    )
}

/// Records a subagent just started: a new foreman's squad, or a worker in its foreman's squad.
#[allow(clippy::collapsible_if)]
pub fn joined(caller: &Caller, handle: &Arc<Handle>, foreman: bool) {
    if foreman {
        squads().insert(
            handle.id.clone(),
            Squad {
                thread: caller.thread.clone(),
                area: handle.description.clone(),
                name: handle.name.clone(),
                members: Vec::new(),
            },
        );
    } else if let Some(id) = foreman_of(caller) {
        if let Some(squad) = squads().get_mut(&id) {
            squad.members.push(handle.clone());
        }
    }
}

/// Whether `id` is a foreman: it does not take one of the live slots.
#[must_use]
pub fn is_foreman(id: &str) -> bool {
    squads().contains_key(id)
}

/// The foreman whose squad `id` works in, if any.
#[must_use]
pub fn squad_of(id: &str) -> Option<String> {
    squads()
        .iter()
        .find(|(_, s)| s.members.iter().any(|h| h.id == id))
        .map(|(foreman, _)| foreman.clone())
}

/// The `open_hive` tool: the only way into a hive.
pub struct OpenHive;

#[async_trait]
impl Tool for OpenHive {
    fn name(&self) -> &str {
        "open_hive"
    }

    fn definition(&self) -> Option<Value> {
        Some(json!({
            "name": "open_hive",
            "description": "Only for very large jobs: at least 3 separate areas and 40 or more worker tasks in all (a whole-codebase migration, a large port). Opens a hive, where you start one foreman per area and each runs its own squad. The person is asked to approve it. Anything smaller: plain subagents with the task tool.",
            "parameters": {
                "type": "object",
                "properties": {
                    "goal": { "type": "string", "description": "The whole job." },
                    "areas": { "type": "array", "description": "One per foreman.", "items": { "type": "object", "properties": {
                        "name": { "type": "string" },
                        "tasks": { "type": "integer", "description": "About how many separate worker tasks this area needs." }
                    }, "required": ["name", "tasks"] } }
                },
                "required": ["goal", "areas"]
            }
        }))
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let Some(caller) = caller() else {
            return ToolResult::failure("no conversation to open a hive in.");
        };
        if caller.depth > 0 {
            return ToolResult::failure("only the conversation's own agent opens a hive.");
        }
        let areas: Vec<(String, usize)> = args["areas"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| {
                        let n = x["tasks"]
                            .as_u64()
                            .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX));
                        (x["name"].as_str().unwrap_or("").to_owned(), n)
                    })
                    .collect()
            })
            .unwrap_or_default();
        match open(&caller.thread, args["goal"].as_str().unwrap_or(""), &areas) {
            Ok(t) => ToolResult::ok(t),
            Err(e) => ToolResult::failure(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchestration::Member;
    use vivianne_core::Mode;

    fn caller(depth: usize, member: Option<&str>) -> Caller {
        Caller {
            thread: "hive-test".to_owned(),
            mode: Mode::Auto,
            folder: std::env::temp_dir(),
            model: None,
            provider: None,
            confinement: vivianne_tools::confinement::Confinement::default(),
            team: false,
            depth,
            member: member.map(|id| Member {
                id: id.to_owned(),
                name: id.to_owned(),
            }),
        }
    }

    #[test]
    fn only_a_foreman_starts_workers_and_its_workers_are_told_whose_squad_they_are_in() {
        assert!(
            may_start(&caller(0, None), "foreman").is_err(),
            "no foreman before a hive is open"
        );
        let small = [
            ("a".to_owned(), 5),
            ("b".to_owned(), 5),
            ("c".to_owned(), 5),
        ];
        assert!(
            open(
                "hive-test",
                "port the whole parser crate to the new AST",
                &small
            )
            .is_err(),
            "15 tasks is plain subagents' work"
        );
        assert!(
            open(
                "hive-test",
                "port the whole parser crate to the new AST",
                &small[..2]
            )
            .is_err()
        );
        let big = [
            ("a".to_owned(), 20),
            ("b".to_owned(), 15),
            ("c".to_owned(), 10),
        ];
        assert!(
            open(
                "hive-test",
                "port the whole parser crate to the new AST",
                &big
            )
            .is_ok()
        );
        assert!(may_start(&caller(0, None), "foreman").is_ok());
        assert!(
            may_start(&caller(1, Some("plain-sub")), "worker").is_err(),
            "a plain subagent starts nothing"
        );
        squads().insert(
            "fm-1".to_owned(),
            Squad {
                thread: "hive-test".to_owned(),
                area: "the parser".to_owned(),
                name: "parser-lead".to_owned(),
                members: Vec::new(),
            },
        );
        let lead = caller(1, Some("fm-1"));
        assert!(may_start(&lead, "worker").is_ok());
        assert!(may_start(&lead, "foreman").is_err());
        let worker = brief(&lead, false, "d", "fix tabs");
        assert!(
            worker.contains("parser-lead's squad")
                && worker.contains("the parser")
                && worker.ends_with("fix tabs"),
            "{worker}"
        );
        assert!(brief(&caller(0, None), true, "d", "the parser").starts_with("You are a foreman"));
        assert_eq!(brief(&caller(0, None), false, "d", "p"), "p");
    }
}
