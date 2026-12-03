//! Which model a coding agent uses. The agent says which models it offers when a session opens; the person's
//! choice is kept per agent in `~/.viv/acp-models.json` (with the last list the agent gave, so the picker can show
//! it before a session is open) and applied each time a session opens. The same file keeps whether the agent
//! answered as signed in.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::json;
use vivianne_ai::paths::{viv_home_path, write_json_atomic};

use super::conn::{Conn, trace};
use super::info::{self, AgentCommand, AgentModel};
use super::registry::Harness;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    #[serde(default)]
    preferred: Option<String>,
    #[serde(default)]
    known: Vec<AgentModel>,
    /// The slash commands it offered last time.
    #[serde(default)]
    commands: Vec<AgentCommand>,
    /// It answered as signed in, and no turn since has said otherwise.
    #[serde(default)]
    signed_in: bool,
    /// It was last found to need a sign-in, so its own word that it has one is not enough.
    #[serde(default)]
    refused: bool,
}

fn path() -> std::path::PathBuf {
    viv_home_path(&["acp-models.json"])
}

/// One change at a time: two at once would each write the file back without the other's.
static WRITING: Mutex<()> = Mutex::new(());

fn read() -> HashMap<String, Entry> {
    read_at(&path())
}

fn read_at(path: &Path) -> HashMap<String, Entry> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn update(harness: &str, change: impl FnOnce(&mut Entry)) {
    update_at(&path(), harness, change);
}

/// Writes only when the change changed something.
fn update_at(path: &Path, harness: &str, change: impl FnOnce(&mut Entry)) {
    let _held = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all = read_at(path);
    let entry = all.entry(harness.to_owned()).or_default();
    let before = entry.clone();
    change(entry);
    if *entry == before {
        return;
    }
    if let Err(e) = write_json_atomic(path, &all) {
        trace("harness", format!("couldn't save what is known of the agent: {e}"));
    }
}

/// The model chosen for this agent, if the person chose one.
#[must_use]
pub fn preferred_model(harness: &str) -> Option<String> {
    read().remove(harness)?.preferred
}

pub(super) fn set_preferred(harness: &str, model: &str) {
    update(harness, |e| e.preferred = Some(model.to_owned()));
}

/// The slash commands this agent offered last time it was running.
#[must_use]
pub fn known_commands(harness: &str) -> Vec<AgentCommand> {
    read().remove(harness).map(|e| e.commands).unwrap_or_default()
}

/// Keeps the commands a running agent offers, so they can be picked before its next session opens.
pub(super) fn remember_commands(conn: &Conn, harness: &str) {
    let offered = conn
        .info
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .commands
        .clone();
    if !offered.is_empty() && offered != known_commands(harness) {
        update(harness, |e| e.commands = offered);
    }
}

/// Whether the agent answered as signed in the last time that was found out.
pub(super) fn signed_in(harness: &str) -> bool {
    read().remove(harness).is_some_and(|e| e.signed_in)
}

pub(super) fn refused(harness: &str) -> bool {
    read().remove(harness).is_some_and(|e| e.refused)
}

pub(super) fn set_signed_in(harness: &str, signed_in: bool) {
    update(harness, |e| {
        e.signed_in = signed_in;
        e.refused = !signed_in;
    });
}

/// The models this agent offered last time it was running.
#[must_use]
pub fn known_models(harness: &str) -> Vec<AgentModel> {
    read().remove(harness).map(|e| e.known).unwrap_or_default()
}

/// Switches a running session to `model_id`.
pub(super) async fn switch(conn: &Conn, session: &str, model_id: &str) -> Result<(), String> {
    let option = info::model_option_id(
        &conn
            .info
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    let (method, params) = match option {
        Some(config_id) => (
            "session/set_config_option",
            json!({ "sessionId": session, "configId": config_id, "value": model_id }),
        ),
        None => (
            "session/set_model",
            json!({ "sessionId": session, "modelId": model_id }),
        ),
    };
    conn.request(method, params, Some(std::time::Duration::from_secs(30)))
        .await
        .map_err(|e| format!("the agent would not switch to {model_id}: {e}"))?;
    let mut info = conn
        .info
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    info.model_id = Some(model_id.to_owned());
    for o in &mut info.config_options {
        if o.get("id").and_then(serde_json::Value::as_str) == Some("model")
            || o.get("category").and_then(serde_json::Value::as_str) == Some("model")
        {
            o["currentValue"] = json!(model_id);
        }
    }
    Ok(())
}

/// A session has opened: remember what the agent offers, and put it on the model the person chose.
pub(super) async fn on_opened(conn: &Conn, harness: &Harness, session: &str) {
    let (offered, current) = {
        let info = conn
            .info
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (info::models_of(&info), info::current_model_id(&info))
    };
    if offered.is_empty() {
        return;
    }
    update(&harness.id, |e| e.known.clone_from(&offered));
    let Some(want) = preferred_model(&harness.id) else {
        return;
    };
    if Some(&want) == current.as_ref() || !offered.iter().any(|m| m.id == want) {
        return;
    }
    if let Err(e) = switch(conn, session, &want).await {
        trace("harness", e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_made_at_once_are_all_kept() {
        let dir = std::env::temp_dir().join(format!("viv-acp-models-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("acp-models.json");
        std::thread::scope(|threads| {
            for n in 0..24 {
                let file = &file;
                threads.spawn(move || {
                    update_at(file, &format!("agent-{n}"), |e| e.signed_in = true);
                });
            }
        });
        let kept = read_at(&file);
        assert_eq!(kept.len(), 24);
        assert!(kept.values().all(|e| e.signed_in));
        let _ = std::fs::remove_dir_all(dir);
    }
}
