//! What this computer offers the person's other devices (its projects, how hard each model can think), and what an order
//! that chose among them gets.

use super::telling::Telling;
use std::path::{Path, PathBuf};
use vivianne_runtime::origin::{Pull, PullState};
use vivianne_runtime::review::store::opened_by_threads;

use vivianne_core::{Mode, Thinking};
use vivianne_providers::acp;

use crate::chat::session::Session;
use vivianne_projects::jobs::{Folder, Kind, LEVELS, MOST_PROJECTS, Order, Place, WORKER_TAKES};
use vivianne_runtime::origin::{By, Origin};
use vivianne_runtime::store::{self, SavedThread};

use super::folder::sha256;

/// The levels that can be asked for. A provider's model takes any (no listing says which reason, and the app sends the
/// level to every one); a coding agent sets its own.
pub(super) fn levels(ours: bool) -> Vec<String> {
    if ours {
        LEVELS.map(str::to_owned).to_vec()
    } else {
        Vec::new()
    }
}

/// What a call says this worker knows. Nothing until the service has shown it reads that: an older one refuses the call.
pub(super) fn supports(newer: bool) -> Vec<String> {
    if newer {
        WORKER_TAKES.map(str::to_owned).to_vec()
    } else {
        Vec::new()
    }
}

pub(super) fn thinking(order: &Order) -> Thinking {
    order
        .thinking
        .as_deref()
        .and_then(|level| serde_json::from_value(level.into()).ok())
        .unwrap_or_default()
}

/// Stays the same for a folder of this computer and says nothing about where it is.
fn folder_id(worker: &str, path: &str) -> String {
    sha256(format!("{worker}\n{path}").as_bytes())[..16].to_owned()
}

/// The person's projects whose folders are there, with the folder, which is never sent.
pub(super) fn projects(worker: &str) -> Vec<(Folder, PathBuf)> {
    vivianne_runtime::projects::list()
        .into_iter()
        .filter_map(|p| {
            let path = p.path.filter(|path| std::path::Path::new(path).is_dir())?;
            let id = folder_id(worker, &path);
            Some((Folder { id, name: p.name }, PathBuf::from(path)))
        })
        .take(MOST_PROJECTS)
        .collect()
}

/// Refuses an order that was meant for the other kind of machine, whatever the service did with it.
pub(super) fn placed(order: &Order, cloud: bool) -> Result<(), String> {
    match order.place {
        Some(Place::Cloud) if !cloud => Err("It was to be done in the cloud.".to_owned()),
        Some(Place::Pc) if cloud => Err("It was to be done on your computer.".to_owned()),
        _ if order.kind == Some(Kind::Superbot)
            && (order.project.is_some() || order.thread.is_some()) =>
        {
            Err("Work for the Superbot section belongs to no project.".to_owned())
        }
        _ if order.kind == Some(Kind::Superbot) && order.mode.is_some() => {
            Err("Work for the Superbot section has no mode to pick.".to_owned())
        }
        _ if cloud && order.project.is_some() => {
            Err("A cloud machine does not have that project.".to_owned())
        }
        _ => Ok(()),
    }
}

/// The modes a coding agent can be held to. These two are put in a mode of their own that asks, and what they ask is
/// answered here; any other may change things without a word. Neither is offered `plan`: what the person allowed in the
/// agent's own settings still runs in it, and may write (Claude's allow rules, Codex's `allow` rules).
pub(super) fn agent_modes(agent: &str) -> Vec<String> {
    if ["claude-acp", "codex-acp"].contains(&agent) {
        vec!["ask".to_owned()]
    } else {
        Vec::new()
    }
}

/// The modes of a whole seat. `auto` needs commands and edits held to the folder.
pub(super) fn seat_modes(agents: bool, confined: bool) -> Vec<String> {
    let mut modes = vec!["ask"];
    if !agents {
        modes.push("plan");
        if confined {
            modes.insert(0, "auto");
        }
    }
    modes.into_iter().map(str::to_owned).collect()
}

/// The job's own folder. The Superbot's work has its own place, which is what marks it: a new one for every task,
/// kept for as long as the person writes on in that task's thread.
pub(super) fn own_folder(order: &Order, saved: Option<&SavedThread>) -> Result<PathBuf, String> {
    if let Some(saved) = saved
        && crate::superbot::is_job(Path::new(&saved.workspace))
    {
        return Ok(PathBuf::from(&saved.workspace));
    }
    Ok(match order.kind {
        Some(Kind::Superbot) => crate::superbot::jobs().join(&order.id),
        _ => super::home()?.join("jobs").join(&order.chat),
    })
}

/// A task for the Superbot's section takes nothing from any other conversation along.
pub(super) fn apart(order: &mut Order) {
    if order.kind == Some(Kind::Superbot) {
        order.earlier.clear();
        order.after = None;
    }
}

/// Said when the Superbot's task asks for Sarvam and there is no key here: never another model in its place.
pub(super) fn no_key(order: &Order, folder: &Path, name: &str, keyed: bool) -> Result<(), String> {
    if order.seat == "sarvam" && crate::superbot::is_job(folder) && !keyed {
        return Err(format!(
            "Add your Sarvam key in Vivianne on {name}. Or pick one of the models that are there."
        ));
    }
    Ok(())
}

/// Refuses what could not be held to: judged by the conversation's folder and model, which may not be the order's.
/// `held`: commands can be kept to a folder here.
pub(super) fn can_keep(order: &Order, folder: &Path, held: bool, name: &str) -> Result<(), String> {
    let apart = crate::superbot::is_job(folder);
    let asked = order.mode.map(|mode| mode.label().to_lowercase());
    // An order for code, or one that picks a mode, never runs where everything runs by itself.
    if apart && (order.kind == Some(Kind::Code) || asked.is_some()) {
        return Err(
            "That conversation is the Superbot's own work: it has no mode and is not coding work."
                .to_owned(),
        );
    }
    if order.seat != acp::PROVIDER {
        // It runs by itself, which is only safe where its writes are held.
        return if apart && !held {
            Err(format!("Update Vivianne on {name}."))
        } else {
            Ok(())
        };
    }
    let modes = agent_modes(&order.model);
    // A coding agent does the Superbot's work only if it asks before it changes anything.
    if apart && modes.is_empty() {
        return Err(
            "That coding agent cannot be started from the phone: it does not ask before it changes files."
                .to_owned(),
        );
    }
    match asked {
        Some(mode) if !modes.contains(&mode) => {
            Err(format!("That coding agent cannot be held to {mode} mode."))
        }
        _ => Ok(()),
    }
}

/// Puts the job's agent in its mode. A mode only narrows: `auto` is the closed list, never the app's Auto. Work apart
/// is the exception the person asked for: it always runs by itself, held to its folder. A coding agent asks either way.
pub(super) fn hold(session: &mut Session, mode: Option<Mode>, folder: &Path, seat: &str) {
    if crate::superbot::is_job(folder) && seat != acp::PROVIDER {
        session.set_mode(Mode::Auto);
        return;
    }
    let plan = mode == Some(Mode::Plan);
    session.set_mode(if plan { Mode::Plan } else { Mode::Ask });
    if let Some(agent) = session.agent() {
        agent.set_delegated();
        if mode == Some(Mode::Ask) {
            agent.set_asks_all();
        }
    }
}

/// The folder of the project the order names, on this computer. Never another in its place.
pub(super) fn folder_of(order: &Order, worker: &str) -> Result<Option<PathBuf>, String> {
    let Some(id) = &order.project else {
        return Ok(None);
    };
    projects(worker)
        .into_iter()
        .find(|(folder, _)| folder.id == *id)
        .map(|(_, path)| Some(path))
        .ok_or_else(|| "That project is not on this computer any more.".to_owned())
}

/// Saves the empty conversation a job in a project starts, so that it goes on like any other of the person's. Its id;
/// `None` when the order starts none.
pub(super) fn begin(order: &Order, worker: &str) -> Result<Option<String>, String> {
    if order.thread.is_some() {
        return Ok(None);
    }
    let Some(folder) = folder_of(order, worker)? else {
        return Ok(None);
    };
    let title = order.title.as_deref().unwrap_or(&order.text);
    let title: String = title
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect();
    let id = uuid::Uuid::new_v4().to_string();
    store::save(&SavedThread {
        id: id.clone(),
        workspace: folder.display().to_string(),
        title,
        title_source: "auto".to_owned(),
        provider: order.seat.clone(),
        model: order.model.clone(),
        mode: crate::app::origins::start_mode(),
        updated_at: store::now(),
        history: Vec::new(),
        parent: None,
        origin: Origin {
            by: By::SuperbotPhone,
            job: Some(order.id.clone()),
            ..Origin::default()
        },
    })?;
    Ok(Some(id))
}

/// Notes on the conversation how its last job ended, and tells the phone of the pull request it opened.
pub(super) fn ended(thread: &str, job: &str, failed: bool, telling: &Telling) {
    let Some((_, origin)) = store::whereabouts(thread) else {
        return;
    };
    // A new one is open; one already noted keeps what was last seen of it.
    let opened = opened_by_threads()
        .get(thread)
        .map(|pull| pull.number)
        .filter(|number| origin.pull.as_ref().is_none_or(|had| had.number != *number));
    let noted = store::change_origin(thread, |origin| {
        origin.job = Some(job.to_owned());
        origin.failed = failed;
        if let Some(number) = opened {
            origin.pull = Some(Pull {
                number,
                state: PullState::Open,
            });
        }
    });
    if let Err(why) = noted {
        vivianne_core::debuglog::log("work", format!("{thread}: {why}"));
    }
    if let Some(number) = opened {
        let body = serde_json::json!({ "text": format!("Opened pull request #{number}"), "failed": false });
        telling.say(format!("pull:{number}"), "step", body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(more: serde_json::Value) -> Order {
        let mut all = serde_json::json!({ "id": "j", "chat": "c", "text": "t", "seat": "s", "model": "m", "at": 1 });
        for (k, v) in more.as_object().unwrap() {
            all[k] = v.clone();
        }
        serde_json::from_value(all).unwrap()
    }

    #[test]
    fn a_job_is_done_only_where_it_was_meant_and_thinks_as_asked() {
        let cloud = order(serde_json::json!({ "place": "cloud" }));
        assert!(placed(&cloud, true).is_ok() && placed(&cloud, false).is_err());
        let pc = order(serde_json::json!({ "place": "pc" }));
        assert!(placed(&pc, false).is_ok() && placed(&pc, true).is_err());
        assert!(placed(&order(serde_json::json!({ "project": "p" })), true).is_err());
        assert_eq!(
            thinking(&order(serde_json::json!({ "thinking": "high" }))),
            Thinking::High
        );
        assert_eq!(thinking(&order(serde_json::json!({}))), Thinking::default());
        assert!(levels(false).is_empty() && levels(true).len() == 4);
        assert_ne!(folder_id("a", "/w/shop"), folder_id("b", "/w/shop"));
        assert!(!folder_id("a", "/w/shop").contains("shop"));
    }
}
