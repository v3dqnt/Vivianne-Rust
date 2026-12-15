//! The hive: how one conversation runs hundreds of subagents. The conversation's own agent (the queen) starts
//! foremen; each foreman owns one area and runs a squad of at most [`SQUAD`] workers, then answers with one digest.
//! Workers past the live limit wait their turn ([`super::subagents`]); foremen don't take a slot, since they mostly
//! wait on their squads. Whole answers stay in the comb, so a digest never loses what a worker found.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use super::Caller;
use super::subagents::Handle;

/// The most workers one foreman has going or waiting at once.
pub const SQUAD: usize = 16;
/// The most foremen one conversation has going at once.
pub const FOREMEN: usize = 16;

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
        return format!("{FOREMAN_BRIEF}\n\nYour area:\n{prompt}");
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
